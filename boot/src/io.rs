//! What core 1 shares with Linux on core 0, besides the console rings:
//! the I/O area in SRAM (`IO`, 16 KiB at 0x20068000), the SIO doorbells and
//! the park handshake for flash writes.
//!
//! The layout is mirrored in linux/drivers/rp2350/rp2350-io.h;
//! change both together. Every field is a little-endian u32. Indices run
//! free (index % slots is the slot). Each side writes only its own fields.
//!
//! | Offset | What |
//! |---|---|
//! | 0x000 | magic "RPIO", version |
//! | 0x040 | network control (`NET_*`) |
//! | 0x080 | SD card control (`BLK_*`), its segment list at 0x0c0 |
//! | 0x100 | flash control (`FL_*`) |
//! | 0x140 | keyboards, mice, pads (`KBD_*`, the USB port's in keyboard mode), their ring at 0x160 |
//! | 0x200 | flash page buffer (256 bytes) |
//! | 0x300 | I2S sound control (`SND_*`), command ring at 0x320 |
//! | 0x400 | the flash routine's stack (1 KiB, top at 0x800) |
//! | 0x800 | network receive ring (core 1 to Linux), `NET_SLOTS` slots |
//! | 0x2000 | network transmit ring (Linux to core 1) |
//! | 0x3800 | core 1's counters (`DBG_*`) |
//! | 0x3900 | SD read slots' control (`BLK_RD_*`), the slots at 0x3a00 |
//!
//! Doorbells: core 1 rings core 0's (`ring_core0`, SIO_IRQ_BELL, IRQ 26
//! on core 0) with `BELL_NET`, `BELL_BLK` or `BELL_KBD` when it hands Linux something;
//! Linux rings core 1's with `BELL1_*` when it queues work, which wakes
//! core 1 from `wfi`.

use core::ptr::{read_volatile, write_volatile};
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering, fence};

pub const IO: usize = 0x2006_8000;
pub const IO_SIZE: usize = 0x4000;
pub const IO_MAGIC: u32 = 0x4f49_5052; // "RPIO"
pub const IO_VERSION: u32 = 1;

// network control
pub const NET: usize = IO + 0x40;
pub const NET_RADIO: usize = NET; // 0 starting, 1 Wi-Fi up, 2 absent, 3 USB Ethernet
pub const RADIO_STARTING: u32 = 0;
pub const RADIO_UP: u32 = 1;
pub const RADIO_ABSENT: u32 = 2;
pub const RADIO_USB: u32 = 3;
pub const NET_LINK: usize = NET + 0x04;
pub const NET_MAC_LO: usize = NET + 0x08;
pub const NET_MAC_HI: usize = NET + 0x0c;
pub const NET_RX_HEAD: usize = NET + 0x10; // Linux
pub const NET_RX_TAIL: usize = NET + 0x14; // core 1
pub const NET_TX_HEAD: usize = NET + 0x18; // core 1
pub const NET_TX_TAIL: usize = NET + 0x1c; // Linux
pub const NET_TX_WAKE: usize = NET + 0x20; // Linux sets, core 1 clears (and rings)
pub const NET_REJOINS: usize = NET + 0x24;
pub const NET_JOINS: usize = NET + 0x28; // successful joins
pub const NET_JOIN_FAILS: usize = NET + 0x2c; // failed attempts
pub const NET_CMD: usize = NET + 0x30; // Linux sets, core 1 clears
pub const NET_CMD_REJOIN: u32 = 1; // leave and join again now
/// core 1: 1 while a USB Ethernet adapter on the host port carries eth0
/// (in place of Wi-Fi, which leaves its network meanwhile; `WIRED`)
pub const NET_WIRED: usize = NET + 0x34;
pub const NET_SLOTS: u32 = 4;
pub const NET_SLOT: usize = 0x600;
/// Slot: u32 length, then the frame.
pub const NET_FRAME_MAX: usize = NET_SLOT - 4;
pub const NET_RX_RING: usize = IO + 0x800;
pub const NET_TX_RING: usize = IO + 0x2000;

// SD card control
pub const BLK: usize = IO + 0x80;
pub const BLK_SECTORS_LO: usize = BLK; // core 1: 0 while no card
pub const BLK_SECTORS_HI: usize = BLK + 0x04;
pub const BLK_GEN: usize = BLK + 0x08; // core 1: bumped on a change of card
pub const BLK_REQ: usize = BLK + 0x0c; // Linux: bumped to submit
pub const BLK_DONE: usize = BLK + 0x10; // core 1: = BLK_REQ when done
pub const BLK_STATUS: usize = BLK + 0x14; // core 1: 0 ok
pub const BLK_OP: usize = BLK + 0x18; // 1 read, 2 write
pub const BLK_NSEG: usize = BLK + 0x1c;
pub const BLK_SECTOR_LO: usize = BLK + 0x20;
pub const BLK_SECTOR_HI: usize = BLK + 0x24;
pub const BLK_READS: usize = BLK + 0x28;
pub const BLK_WRITES: usize = BLK + 0x2c;
pub const BLK_ERRORS: usize = BLK + 0x30;
pub const BLK_CLOCK: usize = BLK + 0x34; // the bus clock, Hz (actual)
pub const BLK_BUSY_US: usize = BLK + 0x38; // time in requests
pub const BLK_BYTES: usize = BLK + 0x3c; // bytes moved
pub const BLK_SEGS: usize = BLK + 0x40; // [addr, len] x BLK_MAX_SEGS
pub const BLK_MAX_SEGS: usize = 8;

// flash control
pub const FL: usize = IO + 0x100;
pub const FL_ENTRY: usize = FL; // the routine (Thumb address)
pub const FL_START: usize = FL + 0x04; // writable region [start, end)
pub const FL_END: usize = FL + 0x08;
pub const FL_ERASES: usize = FL + 0x0c;
pub const FL_PAGES: usize = FL + 0x10;
pub const FL_STALL_MAX_US: usize = FL + 0x14;
pub const FL_STALL_TOTAL_MS: usize = FL + 0x18;
pub const FL_PAGE_BUF: usize = IO + 0x200;

// keyboards, mice and pads (usb_host.rs; linux/drivers/rp2350/rp2350-kbd.c):
// a ring of events, core 1 to Linux. A slot: u32 device (from 1) | kind << 8
// (| a u16 << 16, for KBD_PAD_HELLO), then 12 bytes: the 8-byte boot report
// (kind KBD_REPORT), a mouse's buttons, motion right, motion down and wheel,
// each a byte (KBD_MOUSE), or nothing (KBD_GONE: its keys and buttons are
// all up, and a pad is gone). A joystick or gamepad (only while Linux sets
// KBD_PADS): KBD_PAD_HELLO first, the Linux axis (ABS_*) of each of its 8
// axes (0xff: none), its buttons, flags (bit 0 a gamepad, bit 1 a hat or
// D-pad) and its product ID, the vendor ID in the u16 above; then
// KBD_PAD_AXES, axes 0-5 as i16 (-32768..32767), and KBD_PAD_KEYS, the
// buttons (u32, bit n button n + 1), axes 6 and 7, the hat's x and y (i8,
// -1..1), each when it changes.
pub const KBD: usize = IO + 0x140;
pub const KBD_HEAD: usize = KBD; // Linux: events taken
pub const KBD_TAIL: usize = KBD + 0x04; // core 1: events put
pub const KBD_LEDS: usize = KBD + 0x08; // Linux: the LEDs (the boot output report)
pub const KBD_ATTACHED: usize = KBD + 0x0c; // core 1: keyboards attached now
pub const KBD_DROPS: usize = KBD + 0x10; // core 1: events dropped (the ring was full)
pub const KBD_PADS: usize = KBD + 0x14; // Linux: 1 = it takes pads' events
pub const KBD_RING: usize = IO + 0x160;
pub const KBD_SLOTS: u32 = 8;
pub const KBD_SLOT: usize = 16;
pub const KBD_REPORT: u32 = 0;
pub const KBD_GONE: u32 = 1;
pub const KBD_MOUSE: u32 = 2;
pub const KBD_PAD_HELLO: u32 = 3;
pub const KBD_PAD_AXES: u32 = 4;
pub const KBD_PAD_KEYS: u32 = 5;
const _: () = assert!(KBD_RING + KBD_SLOTS as usize * KBD_SLOT <= FL_PAGE_BUF);

// I2S sound engine (sound.rs; linux/drivers/rp2350/rp2350-sound.c):
// Linux queues 16-byte commands [w0, w1, w2, w3] and rings BELL1_SND;
// core 1 synthesizes OPL2 + 8 tone voices + 8 PCM channels to PIO2 I2S.
pub const SND: usize = IO + 0x300;
pub const SND_READY: usize = SND; // core 1: bit 0 = I2S up, bit 1 = PCM stream supported
pub const SND_READY_UP: u32 = 1 << 0;
pub const SND_CAP_STREAM: u32 = 1 << 1;
pub const SND_RATE: usize = SND + 0x04; // core 1: output sample rate (Hz)
pub const SND_HEAD: usize = SND + 0x08; // core 1: commands consumed
pub const SND_TAIL: usize = SND + 0x0c; // Linux: commands queued
pub const SND_ACTIVE: usize = SND + 0x10; // core 1: active channel/sequencer bitmask
pub const SND_MASTER: usize = SND + 0x14; // Linux: master volume (0..255)
pub const SND_MUSIC_POS: usize = SND + 0x18; // core 1: IMF byte offset
pub const SND_UNDERRUNS: usize = SND + 0x1c; // core 1: DMA half-buffer slips
pub const SND_RING: usize = SND + 0x20; // 8 slots x 16 bytes (0x320..0x3a0)
pub const SND_SLOTS: u32 = 8;
pub const SND_SLOT: usize = 16;
pub const SND_STREAM_RD: usize = SND + 0xa0; // core 1: stream frames consumed
pub const SND_STREAM_WR: usize = SND + 0xa4; // Linux: stream frames written
const _: () = assert!(SND_STREAM_WR + 4 <= IO + 0x400);

pub const FL_STACK_LIMIT: usize = IO + 0x400;
pub const FL_STACK_TOP: usize = IO + 0x800;

// core 1's counters (diagnostics; rp2350-net shows them as core1_stats)
pub const DBG: usize = IO + 0x3800;
pub const DBG_PASSES: usize = DBG; // loop passes
pub const DBG_WAKE_USB: usize = DBG + 0x04; // passes with each source pending
pub const DBG_WAKE_PIO: usize = DBG + 0x08;
pub const DBG_WAKE_BELL: usize = DBG + 0x0c;
pub const DBG_WAKE_TICK: usize = DBG + 0x10;
pub const DBG_JOIN_ERR: usize = DBG + 0x14; // the last failed join's status
pub const DBG_BUS_TIMEOUTS: usize = DBG + 0x18; // gSPI transfers abandoned
pub const DBG_SD_XFER_US: usize = DBG + 0x1c; // SD: time moving data blocks on the bus
pub const DBG_SPI_RXFULL: usize = DBG + 0x20; // gSPI reads that found the RX FIFO full
pub const DBG_SPI_WORDS: usize = DBG + 0x24; // gSPI words read
// the SD card's (sdcard's SdStats; rp2350-sd shows them in stats)
pub const DBG_SD_CRC: usize = DBG + 0x28; // CRC errors, both ways
pub const DBG_SD_REJECTS: usize = DBG + 0x2c; // written blocks the card refused
pub const DBG_SD_TIMEOUTS: usize = DBG + 0x30; // waits for the card that ran out
pub const DBG_SD_FAILED: usize = DBG + 0x34; // requests that failed every try
pub const DBG_SD_INITS: usize = DBG + 0x38; // card initialisations
pub const DBG_SD_BUSY_MAX_US: usize = DBG + 0x3c; // longest busy wait
pub const DBG_SD_LAST_ERR: usize = DBG + 0x40; // kind | byte << 8 (sd.rs, err_code)
pub const DBG_SD_BAD_REQ: usize = DBG + 0x44; // requests refused unread (bad buffers)
pub const DBG_SD_SLOT_WAITS: usize = DBG + 0x48; // read blocks that waited for a free slot
// Wi-Fi receive (wifi.rs, rx_gate; rp2350-net shows them in radio_stats)
pub const DBG_NET_RX_FRAMES: usize = DBG + 0x4c; // data frames read from the chip
pub const DBG_NET_RX_HELD: usize = DBG + 0x50; // polls of the driver that left a frame in the chip
pub const DBG_NET_RX_DISCARDED: usize = DBG + 0x54; // frames thrown away: Linux took none

// The USB port's devices in keyboard mode (usb_host.rs; rp2350-kbd.c's
// usb_devices), one entry for each of the host's device slots, all zero
// while empty: vendor | product << 16; address | class << 8 | subclass <<
// 16 | protocol << 24; configurations | interfaces << 8 | low speed << 16;
// the first four interfaces' classes, a byte each.
// And the last USB_PORTS_N devices plugged in on a hub's port (a ring, by
// USB_PORTS_DONE): hub address | port << 8 | outcome << 16 (usbhost's
// host::outcome: 0 attached); the port's status after.
pub const USB_PORTS: usize = DBG + 0x58;
pub const USB_PORTS_N: usize = 4;
pub const USB_PORTS_DONE: usize = DBG + 0x78;
pub const USB_DEVS: usize = IO + 0x3880;
pub const USB_DEV: usize = 16;
pub const USB_DEVS_N: usize = 8;
const _: () = assert!(USB_DEVS + USB_DEVS_N * USB_DEV <= BLK_RD);

// SD read slots (sd.rs recv_block): core 1 fills them, Linux copies them out
pub const BLK_RD: usize = IO + 0x3900;
pub const BLK_RD_FILLED: usize = BLK_RD; // core 1: blocks handed over
pub const BLK_RD_COPIED: usize = BLK_RD + 0x04; // Linux: blocks copied out
pub const BLK_RD_ON: usize = BLK_RD + 0x08; // Linux: 1 = it copies read blocks out
pub const BLK_RD_BATCH: usize = BLK_RD + 0x0c; // Linux: blocks waiting before a ring (0: 1)
pub const BLK_RD_DEST: usize = BLK_RD + 0x10; // core 1: [slot] where the block goes
pub const BLK_RD_CRC: usize = BLK_RD + 0x20; // core 1: [slot] its CRC16
pub const BLK_RD_SLOT: usize = IO + 0x3a00; // the slots, 512 bytes each
pub const BLK_RD_SLOTS: usize = 3;

// doorbells (bit numbers are the same on both sides)
pub const BELL_NET: u32 = 1 << 0;
pub const BELL_BLK: u32 = 1 << 1;
pub const BELL_KBD: u32 = 1 << 2;
#[allow(dead_code)]
pub const BELL1_NET: u32 = 1 << 0;
#[allow(dead_code)]
pub const BELL1_BLK: u32 = 1 << 1;
pub const BELL1_PARK: u32 = 1 << 2;
#[allow(dead_code)]
pub const BELL1_SND: u32 = 1 << 3;

const SIO: usize = 0xd000_0000;
const DOORBELL_OUT_SET: usize = SIO + 0x180;
pub const DOORBELL_IN_CLR: usize = SIO + 0x18c;
const TIMERAWH: usize = 0x400b_0024;
const TIMERAWL: usize = 0x400b_0028;

#[inline(always)]
pub fn rd(a: usize) -> u32 {
    // SAFETY: fixed RP2350 addresses (registers, the I/O area, flash).
    unsafe { read_volatile(a as *const u32) }
}
#[inline(always)]
pub fn wr(a: usize, v: u32) {
    // SAFETY: as rd.
    unsafe { write_volatile(a as *mut u32, v) }
}

/// Microseconds since boot: TIMER0, which Linux also runs on (read only here).
#[inline(always)]
pub fn now_us() -> u64 {
    loop {
        let (hi, lo, hi2) = (rd(TIMERAWH), rd(TIMERAWL), rd(TIMERAWH));
        if hi == hi2 {
            return (u64::from(hi) << 32) | u64::from(lo);
        }
    }
}

/// Ring the other core's doorbells `bits` (from either core).
#[inline]
pub fn ring_other(bits: u32) {
    fence(Ordering::SeqCst);
    wr(DOORBELL_OUT_SET, bits);
}

/// Zero the area and put the header down (core 0, before core 1 and Linux).
pub fn init() {
    for a in (IO..IO + IO_SIZE).step_by(4) {
        wr(a, 0);
    }
    wr(IO + 4, IO_VERSION);
    fence(Ordering::SeqCst);
    wr(IO, IO_MAGIC);
}

// ---- park: core 1 off XIP while core 0 writes flash -----------------------------

/// Monotonic park epoch: odd values mean core 0 is requesting core 1 to park
/// in SRAM; even values mean core 1 may run freely. Using an epoch instead of
/// a bool prevents a stale `PARK_ACK` after a timeout from fooling the next
/// flash call.
pub static PARK_REQ: AtomicU32 = AtomicU32::new(0);
pub static PARK_ACK: AtomicU32 = AtomicU32::new(0);

/// Whether core 0 is currently asking core 1 to stay out of XIP flash/PSRAM.
#[inline(always)]
pub fn park_requested() -> bool {
    PARK_REQ.load(Ordering::Acquire) & 1 != 0
}

/// Core 1, at the top of its loop: if core 0 asked, wait in SRAM until it
/// lets go.
#[inline(always)]
pub fn serve_park() {
    let req = PARK_REQ.load(Ordering::Acquire);
    if req & 1 != 0 {
        parked(req);
    }
}

/// A leaf in SRAM: no flash or PSRAM access until core 0 is done.
#[inline(never)]
#[unsafe(link_section = ".data.ram_func.parked")]
fn parked(req: u32) {
    PARK_ACK.store(req, Ordering::Release);
    while PARK_REQ.load(Ordering::Acquire) == req {
        core::hint::spin_loop();
    }
    PARK_ACK.store(req.wrapping_add(1), Ordering::Release);
}

// ---- frame rings ------------------------------------------------------------------

/// The frame rings (and `NET_LINK`) are the USB Ethernet adapter's
/// (usb_host.rs), not Wi-Fi's (wifi.rs), which keeps off them while this is
/// set and publishes its own link again when it is cleared. Core 1 only.
pub static WIRED: AtomicBool = AtomicBool::new(false);

/// One side of a frame ring in the I/O area.
pub struct Ring {
    head: usize,
    tail: usize,
    base: usize,
}

pub const RX: Ring = Ring {
    head: NET_RX_HEAD,
    tail: NET_RX_TAIL,
    base: NET_RX_RING,
};
pub const TX: Ring = Ring {
    head: NET_TX_HEAD,
    tail: NET_TX_TAIL,
    base: NET_TX_RING,
};

impl Ring {
    pub fn is_empty(&self) -> bool {
        rd(self.head) == rd(self.tail)
    }
    /// Producer: a free slot?
    pub fn has_room(&self) -> bool {
        rd(self.tail).wrapping_sub(rd(self.head)) < NET_SLOTS
    }
    /// Producer: fill the next slot (`fill` returns the length).
    pub fn push_with(&self, fill: impl FnOnce(&mut [u8]) -> usize) -> bool {
        if !self.has_room() {
            return false;
        }
        fence(Ordering::Acquire);
        let t = rd(self.tail);
        let slot = self.base + (t % NET_SLOTS) as usize * NET_SLOT;
        // SAFETY: a free slot of the ring, which the consumer leaves alone
        // until the tail moves past it.
        let buf = unsafe { core::slice::from_raw_parts_mut((slot + 4) as *mut u8, NET_FRAME_MAX) };
        let n = fill(buf).min(NET_FRAME_MAX);
        wr(slot, n as u32);
        fence(Ordering::SeqCst);
        wr(self.tail, t.wrapping_add(1));
        true
    }
    /// Consumer: hand the oldest frame to `take`, then free its slot.
    pub fn pop_with<R>(&self, take: impl FnOnce(&[u8]) -> R) -> Option<R> {
        let h = rd(self.head);
        if rd(self.tail) == h {
            return None;
        }
        fence(Ordering::SeqCst);
        let slot = self.base + (h % NET_SLOTS) as usize * NET_SLOT;
        let n = (rd(slot) as usize).min(NET_FRAME_MAX);
        // SAFETY: a published slot; the producer leaves it alone until the
        // head moves past it.
        let r = take(unsafe { core::slice::from_raw_parts((slot + 4) as *const u8, n) });
        fence(Ordering::SeqCst);
        wr(self.head, h.wrapping_add(1));
        fence(Ordering::SeqCst);
        Some(r)
    }
    /// Producer: copy `data` into the free tail slot at byte offset `off`,
    /// returning the slot's `tail` index. Call `commit_tail` once complete.
    pub fn write_tail(&self, off: usize, data: &[u8]) -> Option<u32> {
        let end = off.checked_add(data.len())?;
        if !self.has_room() || end > NET_FRAME_MAX {
            return None;
        }
        fence(Ordering::Acquire);
        let t = rd(self.tail);
        let slot = self.base + (t % NET_SLOTS) as usize * NET_SLOT;
        // SAFETY: free ring slot; consumer does not read until `tail` advances.
        let buf = unsafe { core::slice::from_raw_parts_mut((slot + 4) as *mut u8, NET_FRAME_MAX) };
        buf[off..end].copy_from_slice(data);
        Some(t)
    }
    /// Producer: publish `len` bytes previously written into `write_tail`.
    pub fn commit_tail(&self, t: u32, len: usize) {
        let slot = self.base + (t % NET_SLOTS) as usize * NET_SLOT;
        wr(slot, len.min(NET_FRAME_MAX) as u32);
        fence(Ordering::SeqCst);
        wr(self.tail, t.wrapping_add(1));
    }
    /// Consumer: inspect the oldest published frame and copy up to `dst.len()`
    /// bytes starting at byte offset `off`. Returns `(frame_len, copied, head)`
    /// without keeping a shared-SRAM reference alive across `release_head`.
    pub fn read_head_chunk(&self, off: usize, dst: &mut [u8]) -> Option<(usize, usize, u32)> {
        let h = rd(self.head);
        if rd(self.tail) == h {
            return None;
        }
        fence(Ordering::SeqCst);
        let slot = self.base + (h % NET_SLOTS) as usize * NET_SLOT;
        let len = (rd(slot) as usize).min(NET_FRAME_MAX);
        let copied = if off < len {
            let n = (len - off).min(dst.len());
            // SAFETY: published ring slot; producer does not overwrite until `head` advances.
            let src = unsafe { core::slice::from_raw_parts((slot + 4 + off) as *const u8, n) };
            dst[..n].copy_from_slice(src);
            n
        } else {
            0
        };
        Some((len, copied, h))
    }
    /// Consumer: release the head slot read via `read_head_chunk`.
    pub fn release_head(&self, h: u32) {
        fence(Ordering::SeqCst);
        wr(self.head, h.wrapping_add(1));
        fence(Ordering::SeqCst);
    }
}
