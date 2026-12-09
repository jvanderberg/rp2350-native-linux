//! Core-1 I2S audio service (`synth` crate on PIO2 SM0 + DMA channel 6).
//!
//! Runs continuously once Linux boots when I2S pins are configured and the
//! device tree has `sound@20068300` (disabling Linux's `/dev/pio2`).
//!
//! DMA channel 6 loops endlessly (`RING_SIZE = 11`, 2048 bytes = 512 stereo
//! 16-bit frames = two 8 ms halves at 32 kHz) over `DmaBuf` on core 1's stack
//! (keeping `.data`/`.bss` and core 0's stack untouched). On each `poll()`
//! pass core 1 drains commands from `io::SND_RING` and, whenever DMA crosses
//! into the opposite half, renders 256 stereo frames into the half DMA just
//! finished reading.
//!
//! When the synth is idle (silent), PIO2 SM0 is paused with BCLK, LRC and DIN
//! held low (stopped simultaneously so MAX98357A never sees BCLK without LRC),
//! putting MAX98357A into hardware standby so the speaker stays completely cool.

use core::sync::atomic::{Ordering, fence};

use crate::i2s;
use crate::io::{self, rd, wr};
use crate::pins;
use rp235x_hal as hal;
use synth::Synth;

const PIO2: usize = 0x5040_0000;
const PIO2_TXF0: usize = PIO2 + 0x010;
const SET: usize = 0x2000;
const CLR: usize = 0x3000;
const CTRL_SM0_EN: u32 = 1 << 0;

/// DMA channel 6 (0-1 display, 2 radio, 3-4 SD card, 5 display stream, 7 the
/// kernel's display copy (rp2350-glass.c), 12-15 Linux's PIO).
const DMA_CH: usize = 6;
const DMA: usize = 0x5000_0000;
const CH_BASE: usize = DMA + 0x40 * DMA_CH;
const CH_READ_ADDR: usize = CH_BASE;
const CH_WRITE_ADDR: usize = CH_BASE + 0x04;
const CH_TRANS_COUNT: usize = CH_BASE + 0x08;
const CH_CTRL_TRIG: usize = CH_BASE + 0x0c;
const CH_AL1_CTRL: usize = CH_BASE + 0x10;
const DMA_CHAN_ABORT: usize = DMA + 0x464;
const DREQ_PIO2_TX0: u32 = 16;
/// MODE ENDLESS (RP2350 datasheet 12.6.10).
const TRANS_ENDLESS: u32 = 0xf << 28 | 1;
/// CTRL: enable, 32-bit words, read increment, 2048-byte read ring (2^11),
/// chained to self (no chain), paced by PIO2 SM0 TX, no interrupt.
const DMA_CTRL: u32 =
    1 | 2 << 2 | 1 << 4 | 11 << 8 | (DMA_CH as u32) << 13 | DREQ_PIO2_TX0 << 17 | 1 << 23;

const HALF_FRAMES: usize = 256;
const BUF_FRAMES: usize = HALF_FRAMES * 2;
/// Half-buffer size in bytes is 1024 (2^10) -> bit 10 selects the active half.
const HALF_SHIFT: u32 = 10;
/// Silent 8 ms half-buffers to stream before putting MAX98357A into standby (~1 s).
const IDLE_HALVES_BEFORE_STANDBY: u8 = 125;

/// 2048-byte aligned double buffer on core 1's stack (DMA `RING_SIZE = 11`).
/// Wrapped in `UnsafeCell` because DMA ch 6 continuously reads one half while
/// core 1 renders the other.
#[repr(align(2048))]
pub struct DmaBuf(core::cell::UnsafeCell<[u32; BUF_FRAMES]>);

impl DmaBuf {
    pub const fn new() -> Self {
        Self(core::cell::UnsafeCell::new([0; BUF_FRAMES]))
    }

    #[inline(always)]
    fn base_ptr(&self) -> *mut u32 {
        self.0.get().cast::<u32>()
    }
}

/// Kernel RAM range in PSRAM (ATRANS5/6): core 1 validates every address Linux
/// passes before reading it, and never writes Linux's RAM.
const PSRAM_START: u32 = 0x1140_0000;

/// Parameters passed from core 0 to core 1 (`Io` stays tiny).
#[derive(Clone, Copy)]
pub struct SoundCfg {
    pub pins: [u8; 3],
    pub psram_size: u32,
}

/// Unreset PIO2 and DMA on core 0 before spawning core 1.
pub fn reset_hw(resets: &mut hal::pac::RESETS) {
    resets.reset().modify(|_, w| w.pio2().set_bit());
    resets.reset().modify(|_, w| w.pio2().clear_bit());
    while !resets.reset_done().read().pio2().bit() {}
    resets.reset().modify(|_, w| w.dma().clear_bit());
    while !resets.reset_done().read().dma().bit() {}
}

pub struct SoundService<'a> {
    buf: &'a DmaBuf,
    synth: Synth,
    pins: [u8; 3],
    sys_hz: u32,
    psram_end: u32,
    buf_base: u32,
    last_half: usize,
    head: u32,
    underruns: u32,
    running: bool,
    idle_halves: u8,
}

impl<'a> SoundService<'a> {
    /// Initialize PIO2 SM0 in paused standby (`BCLK = LRC = DIN = 0`) so
    /// MAX98357A draws zero speaker current until audio is actually played.
    #[inline(never)]
    pub fn start(buf: &'a DmaBuf, cfg: SoundCfg, sys_hz: u32) -> Self {
        let ptr = buf.base_ptr();
        // SAFETY: DMA ch 6 is not running yet; `ptr` points to `BUF_FRAMES` u32s.
        unsafe { core::ptr::write_bytes(ptr, 0, BUF_FRAMES) };
        let buf_base = ptr as u32;
        fence(Ordering::SeqCst);

        i2s::setup_sm0(PIO2, pins::FUNC_PIO2, sys_hz, cfg.pins);

        let synth = Synth::new();
        wr(io::SND_RATE, i2s::SAMPLE_HZ);
        wr(io::SND_HEAD, 0);
        wr(io::SND_TAIL, 0);
        wr(io::SND_ACTIVE, 0);
        wr(io::SND_MASTER, u32::from(synth.master_vol));
        wr(io::SND_MUSIC_POS, 0);
        wr(io::SND_UNDERRUNS, 0);
        wr(io::SND_STREAM_RD, 0);
        wr(io::SND_STREAM_WR, 0);
        fence(Ordering::SeqCst);
        wr(io::SND_READY, io::SND_READY_UP | io::SND_CAP_STREAM);

        Self {
            buf,
            synth,
            pins: cfg.pins,
            sys_hz,
            psram_end: PSRAM_START.saturating_add(cfg.psram_size),
            buf_base,
            last_half: 0,
            head: 0,
            underruns: 0,
            running: false,
            idle_halves: 0,
        }
    }

    /// Wake PIO2 SM0 + DMA ch 6 from standby when audio starts.
    fn start_stream(&mut self, read_u8: &impl Fn(u32) -> u8) {
        let ptr = self.buf.base_ptr();
        // SAFETY: DMA ch 6 is stopped; core 1 owns both halves exclusively.
        let half0 = unsafe { core::slice::from_raw_parts_mut(ptr, HALF_FRAMES) };
        let half1 = unsafe { core::slice::from_raw_parts_mut(ptr.add(HALF_FRAMES), HALF_FRAMES) };
        self.synth.render(half0, read_u8);
        self.synth.render(half1, read_u8);
        fence(Ordering::SeqCst);

        i2s::setup_sm0(PIO2, pins::FUNC_PIO2, self.sys_hz, self.pins);
        wr(CH_READ_ADDR, self.buf_base);
        wr(CH_WRITE_ADDR, PIO2_TXF0 as u32);
        wr(CH_TRANS_COUNT, TRANS_ENDLESS);
        wr(CH_CTRL_TRIG, DMA_CTRL);
        wr(PIO2 + SET, CTRL_SM0_EN);

        self.last_half = 0;
        self.idle_halves = 0;
        self.running = true;
    }

    /// Stop PIO2 SM0 and DMA ch 6 cleanly so BCLK + LRC halt synchronously and
    /// return low, placing MAX98357A into hardware standby (Hi-Z outputs).
    fn stop_stream(&mut self) {
        // Stop SM0 first so BCLK and LRC halt together on the same cycle.
        wr(PIO2 + CLR, CTRL_SM0_EN);
        // Stop DMA (RP2350-E5: disable channel before abort).
        wr(CH_AL1_CTRL, DMA_CTRL & !1);
        wr(DMA_CHAN_ABORT, 1 << DMA_CH);
        while rd(DMA_CHAN_ABORT) & (1 << DMA_CH) != 0 {}
        // Re-park all three pins low (LRC=0, BCLK=0, DIN=0) ready for next wake.
        i2s::setup_sm0(PIO2, pins::FUNC_PIO2, self.sys_hz, self.pins);
        self.running = false;
        self.idle_halves = 0;
    }

    /// Drain queued commands from Linux and render the next 8 ms DMA half-buffer
    /// whenever DMA advances past it. Never inlined: keeps the synth code in
    /// flash instead of growing `core1_loop`'s `.core1_text` in SRAM.
    #[inline(never)]
    pub fn poll(&mut self) {
        let psram_end = self.psram_end;
        let read_u8 = |addr: u32| -> u8 {
            if (PSRAM_START..psram_end).contains(&addr) {
                // SAFETY: validated kernel PSRAM address in ATRANS5/6 (read-only).
                unsafe { core::ptr::read_volatile(addr as *const u8) }
            } else {
                0
            }
        };

        // Pick up any master volume update from Linux.
        let m = rd(io::SND_MASTER).min(255) as u8;
        self.synth.master_vol = m;

        // Pick up any newly written PCM stream frames before handling commands.
        if self.synth.stream.is_active() && !self.synth.stream.is_eof() {
            let stream_wr = rd(io::SND_STREAM_WR);
            fence(Ordering::Acquire);
            self.synth.set_stream_wr(stream_wr);
        }

        // Drain commands queued by Linux.
        let tail = rd(io::SND_TAIL);
        if self.head != tail {
            fence(Ordering::Acquire);
            while self.head != tail {
                let slot = io::SND_RING + ((self.head % io::SND_SLOTS) as usize) * io::SND_SLOT;
                let w0 = rd(slot);
                let w1 = rd(slot + 4);
                let w2 = rd(slot + 8);
                let w3 = rd(slot + 12);
                self.synth.exec(w0, w1, w2, w3, &read_u8);
                self.head = self.head.wrapping_add(1);
            }
            if self.synth.stream.is_active() && !self.synth.stream.is_eof() {
                let stream_wr = rd(io::SND_STREAM_WR);
                fence(Ordering::Acquire);
                self.synth.set_stream_wr(stream_wr);
            }
            wr(io::SND_STREAM_RD, self.synth.stream_rd());
            wr(io::SND_ACTIVE, self.synth.active_mask());
            wr(io::SND_MUSIC_POS, self.synth.music_pos());
            fence(Ordering::Release);
            wr(io::SND_HEAD, self.head);
        }

        if !self.running {
            if self.synth.is_audible() {
                self.start_stream(&read_u8);
                wr(io::SND_STREAM_RD, self.synth.stream_rd());
                wr(io::SND_ACTIVE, self.synth.active_mask());
                wr(io::SND_MUSIC_POS, self.synth.music_pos());
            }
            return;
        }

        // Check which 1024-byte half DMA is currently reading.
        let cur_addr = rd(CH_READ_ADDR);
        let cur_half = ((cur_addr.wrapping_sub(self.buf_base) >> HALF_SHIFT) & 1) as usize;
        if cur_half != self.last_half {
            let fill_half = self.last_half;
            self.last_half = cur_half;
            let start = fill_half * HALF_FRAMES;
            let audible = self.synth.is_audible();
            // SAFETY: DMA ch 6 is reading the other half (`cur_half`); this half
            // is within `BUF_FRAMES` and only touched by core 1.
            let half = unsafe {
                core::slice::from_raw_parts_mut(self.buf.base_ptr().add(start), HALF_FRAMES)
            };
            self.synth.render(half, &read_u8);
            fence(Ordering::Release);

            // Detect if rendering ran past the 8 ms half-buffer boundary.
            let after_half =
                ((rd(CH_READ_ADDR).wrapping_sub(self.buf_base) >> HALF_SHIFT) & 1) as usize;
            if after_half != cur_half {
                self.underruns = self.underruns.wrapping_add(1);
                wr(io::SND_UNDERRUNS, self.underruns);
            }

            wr(io::SND_STREAM_RD, self.synth.stream_rd());
            wr(io::SND_ACTIVE, self.synth.active_mask());
            wr(io::SND_MUSIC_POS, self.synth.music_pos());

            if audible || self.synth.is_audible() {
                self.idle_halves = 0;
            } else {
                self.idle_halves = self.idle_halves.saturating_add(1);
                if self.idle_halves >= IDLE_HALVES_BEFORE_STANDBY {
                    self.stop_stream();
                }
            }
        }
    }
}
