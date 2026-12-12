//! The USB port as a host, for keyboards, mice and joysticks or gamepads
//! (setup's "USB port: keyboards"):
//! the RP2350's USB controller in host mode under the `usbhost` crate, on
//! core 1 while Linux runs. The port is then not the console: Linux's
//! console is the HDMI display (fdt.rs), and what Linux still writes to
//! ttyRC0 is dropped here (`console::ring_keep_room`), keeping the last
//! few KiB in the ring for a debugger.
//!
//! The controller (RP2350 datasheet 12.7; the register use follows
//! TinyUSB's hcd_rp2040.c):
//! - **Control transfers** on EPX, one transaction at a time (every buffer
//!   is its transfer's last), each waited for with a timeout: the
//!   controller itself retries a NAK, so a device that never answers is
//!   stopped (`STOP_TRANS`) and its transfer is a `Timeout`.
//! - **Interrupt pipes** 1-15 are the controller's interrupt endpoints,
//!   which it polls on its own at their interval; a packet in is taken
//!   from its buffer, and the buffer given back, by `pipe_take`.
//! - No USB interrupt: core 1's loop polls the host every pass, at least
//!   every millisecond (its SysTick), which is the keyboards' latency on
//!   top of their own interval.
//!
//! The keys, the mice's reports and the pads' go to Linux through the I/O
//! area's keyboard ring (`io::KBD_*`, `BELL_KBD`).
//!
//! A USB Ethernet adapter (CDC-ECM) carries Linux's eth0 while its cable
//! has a link: its frames go through the frame rings (`io::RX`, `io::TX`)
//! that Wi-Fi's otherwise do (`io::WIRED`; Wi-Fi leaves its network
//! meanwhile, wifi.rs). Linux keeps its MAC address (the adapter passes every frame,
//! and those to other unicast addresses are dropped here), and sees its
//! link go down for `HANDOVER_US` at each change of hands, which makes it
//! ask for a lease again (S41linkwatch).

use core::future::Future;
use core::pin::Pin;
use core::sync::atomic::{Ordering, fence};
use core::task::{Context, Poll, Waker};

use crate::io::{self, now_us, rd, wr};
use usbhost::hid::{PAD_AXES, PadCaps, PadState};
use usbhost::host::{DevInfo, MAX_PADS};
use usbhost::{Bus, Error, Keys, Setup, Speed, Target};

const RESETS: usize = 0x4002_0000;
const RESET_DONE: usize = RESETS + 0x08;
const RESET_USBCTRL: u32 = 1 << 28;
const SET: usize = 0x2000;
const CLR: usize = 0x3000;

const USB: usize = 0x5011_0000;
const ADDR_ENDP: usize = USB;
const fn int_addr_endp(pipe: u8) -> usize {
    USB + 4 * pipe as usize
}
const MAIN_CTRL: usize = USB + 0x40;
const SIE_CTRL: usize = USB + 0x4c;
const SIE_STATUS: usize = USB + 0x50;
const INT_EP_CTRL: usize = USB + 0x54;
const BUFF_STATUS: usize = USB + 0x58;
const NAK_POLL: usize = USB + 0x6c;
/// NAK_POLL's delays: a NAK is retried after 10 us (low and full speed alike).
const NAK_DELAYS: u32 = 10 << 16 | 10;
/// NAK_POLL: stop EPX's transaction on a NAK (RP2350 datasheet 12.7.2.2.2),
/// and the write-1-to-clear flag that it did.
const NAK_STOP_EPX: u32 = 1 << 26;
const NAK_EPX_STOPPED: u32 = 1 << 27;
const USB_MUXING: usize = USB + 0x74;
const USB_PWR: usize = USB + 0x78;
const INTE: usize = USB + 0x90;

const MAIN_CONTROLLER_EN: u32 = 1 << 0;
const MAIN_HOST: u32 = 1 << 1;
const MUX_TO_PHY: u32 = 1 << 0;
const MUX_SOFTCON: u32 = 1 << 3;
const PWR_VBUS_DETECT: u32 = 1 << 2;
const PWR_VBUS_DETECT_OVERRIDE: u32 = 1 << 3;

const SIE_START_TRANS: u32 = 1 << 0;
const SIE_SEND_SETUP: u32 = 1 << 1;
const SIE_SEND_DATA: u32 = 1 << 2;
const SIE_RECEIVE_DATA: u32 = 1 << 3;
const SIE_STOP_TRANS: u32 = 1 << 4;
const SIE_PREAMBLE_EN: u32 = 1 << 6;
const SIE_SOF_EN: u32 = 1 << 9;
const SIE_KEEP_ALIVE_EN: u32 = 1 << 10;
const SIE_RESET_BUS: u32 = 1 << 13;
const SIE_PULLDOWN_EN: u32 = 1 << 15;
const SIE_EP0_INT_1BUF: u32 = 1 << 29;
/// What SIE_CTRL always has in host mode: SOFs (and low-speed keep-alives),
/// the pull-downs a host has.
const SIE_BASE: u32 = SIE_SOF_EN | SIE_KEEP_ALIVE_EN | SIE_PULLDOWN_EN | SIE_EP0_INT_1BUF;

const ST_SPEED_SHIFT: u32 = 8;
const ST_TRANS_COMPLETE: u32 = 1 << 18;
const ST_CRC_ERROR: u32 = 1 << 24;
const ST_BIT_STUFF_ERROR: u32 = 1 << 25;
const ST_RX_OVERFLOW: u32 = 1 << 26;
const ST_RX_TIMEOUT: u32 = 1 << 27;
const ST_STALL_REC: u32 = 1 << 29;
const ST_DATA_SEQ_ERROR: u32 = 1 << 31;
const ST_ERRORS: u32 =
    ST_CRC_ERROR | ST_BIT_STUFF_ERROR | ST_RX_OVERFLOW | ST_RX_TIMEOUT | ST_DATA_SEQ_ERROR;
/// The write-1-to-clear event bits of SIE_STATUS (not the speed field:
/// writing it acknowledges a connection, which nothing here waits for).
const ST_CLEAR: u32 = 0xff0f_0800;
/// How long a data transaction's TRANS_COMPLETE may trail its buffer.
const TRAIL_US: u64 = 100;

const INTEP_DIR_OUT: u32 = 1 << 25;
const INTEP_PREAMBLE: u32 = 1 << 26;

// the DPRAM in host mode
const DPRAM: usize = 0x5010_0000;
const SETUP_PACKET: usize = DPRAM;
const fn int_ep_ctrl(pipe: u8) -> usize {
    DPRAM + 8 * pipe as usize
}
const EPX_BUF_CTRL: usize = DPRAM + 0x80;
const fn int_buf_ctrl(pipe: u8) -> usize {
    DPRAM + 0x80 + 8 * pipe as usize
}
const EPX_CTRL: usize = DPRAM + 0x100;
const EPX_DATA: usize = DPRAM + 0x180;
const fn int_data(pipe: u8) -> usize {
    DPRAM + 0x200 + 64 * (pipe as usize - 1)
}
const PIPES: u8 = 15;

const EP_ENABLE: u32 = 1 << 31;
const EP_INT_PER_BUFF: u32 = 1 << 29;
const EP_TYPE_CONTROL: u32 = 0 << 26;
const EP_TYPE_BULK: u32 = 2 << 26;
const EP_TYPE_INTERRUPT: u32 = 3 << 26;
const EP_INTERVAL_SHIFT: u32 = 16;

const BUF_FULL: u32 = 1 << 15;
const BUF_LAST: u32 = 1 << 14;
const BUF_DATA1: u32 = 1 << 13;
const BUF_AVAILABLE: u32 = 1 << 10;
const BUF_LEN: u32 = 0x3ff;

/// A transaction that hasn't finished in this long is stopped.
const TRANSACTION_US: u64 = 500_000;
/// How long a bulk transaction is waited for without giving the rest of
/// core 1's loop a turn (a 64-byte packet at full speed, through a hub, is
/// under 100 us; a NAK the controller stops at, a few).
const BULK_SPIN_US: u64 = 300;

/// The controller, out of reset, as a host.
pub struct RpBus {
    /// The next DATA PID of each interrupt pipe (DATA1 if set).
    pid: [bool; PIPES as usize + 1],
    mps: [u16; PIPES as usize + 1],
}

/// A few clk_usb cycles: the controller needs a buffer's other bits before
/// AVAILABLE, and SIE_CTRL's before START_TRANS (TinyUSB: 12 cycles at
/// 48 MHz; this is more at any clk_sys the stub runs).
#[inline(always)]
fn settle() {
    for _ in 0..128 {
        cortex_m::asm::nop();
    }
}

fn set_buf(at: usize, v: u32) {
    wr(at, v & !BUF_AVAILABLE);
    settle();
    wr(at, v);
}

fn start(flags: u32) {
    wr(SIE_CTRL, SIE_BASE | (flags & !SIE_START_TRANS));
    settle();
    wr(SIE_CTRL, SIE_BASE | flags);
}

/// Waits for a pass of core 1's loop.
struct YieldNow(bool);
impl Future for YieldNow {
    type Output = ();
    fn poll(mut self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<()> {
        if self.0 {
            Poll::Ready(())
        } else {
            self.0 = true;
            Poll::Pending
        }
    }
}

async fn yield_now() {
    YieldNow(false).await
}

impl RpBus {
    /// Resets the controller and makes it a host. Core 1, once the USB
    /// console is done with (it is the same controller).
    pub fn new() -> RpBus {
        wr(RESETS + SET, RESET_USBCTRL);
        wr(RESETS + CLR, RESET_USBCTRL);
        while rd(RESET_DONE) & RESET_USBCTRL == 0 {}
        for a in (DPRAM..DPRAM + 0x1000).step_by(4) {
            wr(a, 0);
        }
        wr(USB_MUXING, MUX_TO_PHY | MUX_SOFTCON);
        wr(USB_PWR, PWR_VBUS_DETECT | PWR_VBUS_DETECT_OVERRIDE);
        // PHY_ISO (bit 2, set at reset on the RP2350) off with the rest
        wr(MAIN_CTRL, MAIN_CONTROLLER_EN | MAIN_HOST);
        wr(SIE_CTRL, SIE_BASE);
        wr(NAK_POLL, NAK_DELAYS);
        wr(INTE, 0);
        wr(SIE_STATUS, ST_CLEAR);
        RpBus {
            pid: [false; PIPES as usize + 1],
            mps: [0; PIPES as usize + 1],
        }
    }

    fn speed() -> Option<Speed> {
        match rd(SIE_STATUS) >> ST_SPEED_SHIFT & 3 {
            1 => Some(Speed::Low),
            2 => Some(Speed::Full),
            _ => None,
        }
    }

    /// One transaction on EPX: SETUP (the packet at SETUP_PACKET), IN (up to
    /// `len` bytes into EPX_DATA) or OUT (`len` bytes from EPX_DATA). The
    /// bytes moved.
    async fn transaction(
        &mut self,
        t: Target,
        kind: u32,
        len: usize,
        data1: bool,
    ) -> Result<usize, Error> {
        self.transaction_on(t, None, kind, len, data1)
            .await
            .map(|n| n.unwrap_or(0))
    }

    /// `transaction` on endpoint 0 (`bulk` None) or on bulk endpoint `bulk`,
    /// where an IN stops at the first NAK (None: the device had nothing).
    async fn transaction_on(
        &mut self,
        t: Target,
        bulk: Option<u8>,
        kind: u32,
        len: usize,
        data1: bool,
    ) -> Result<Option<usize>, Error> {
        let (ep, ty) = match bulk {
            Some(ep) => (ep & 0x0f, EP_TYPE_BULK),
            None => (0, EP_TYPE_CONTROL),
        };
        let stop_on_nak = bulk.is_some() && kind == SIE_RECEIVE_DATA;
        wr(ADDR_ENDP, u32::from(t.addr) | u32::from(ep) << 16);
        wr(
            EPX_CTRL,
            EP_ENABLE | EP_INT_PER_BUFF | ty | (EPX_DATA - DPRAM) as u32,
        );
        let stop = if stop_on_nak { NAK_STOP_EPX } else { 0 };
        wr(NAK_POLL, NAK_DELAYS | NAK_EPX_STOPPED | stop);
        wr(SIE_STATUS, ST_CLEAR);
        wr(BUFF_STATUS, 1);
        let pid = if data1 { BUF_DATA1 } else { 0 };
        match kind {
            SIE_RECEIVE_DATA => set_buf(EPX_BUF_CTRL, BUF_LAST | pid | BUF_AVAILABLE | len as u32),
            SIE_SEND_DATA => set_buf(
                EPX_BUF_CTRL,
                BUF_LAST | pid | BUF_FULL | BUF_AVAILABLE | len as u32,
            ),
            _ => {}
        }
        let pre = if t.preamble { SIE_PREAMBLE_EN } else { 0 };
        start(kind | pre | SIE_START_TRANS);
        let t0 = now_us();
        loop {
            let st = rd(SIE_STATUS);
            let done = if kind == SIE_SEND_SETUP {
                st & ST_TRANS_COMPLETE != 0
            } else {
                rd(BUFF_STATUS) & 1 != 0
            };
            if done {
                // a data transaction's TRANS_COMPLETE, taken now so the
                // next SETUP doesn't see it as its own
                let t1 = now_us();
                while kind != SIE_SEND_SETUP
                    && rd(SIE_STATUS) & ST_TRANS_COMPLETE == 0
                    && now_us() - t1 < TRAIL_US
                {}
                wr(SIE_STATUS, ST_TRANS_COMPLETE);
                wr(BUFF_STATUS, 1);
                let n = (rd(EPX_BUF_CTRL) & BUF_LEN) as usize;
                return Ok(Some(if kind == SIE_RECEIVE_DATA { n } else { len }));
            }
            if stop_on_nak && rd(NAK_POLL) & NAK_EPX_STOPPED != 0 {
                // the device had nothing, and the controller has stopped
                wr(NAK_POLL, NAK_DELAYS | NAK_EPX_STOPPED);
                wr(EPX_BUF_CTRL, 0);
                wr(SIE_STATUS, ST_CLEAR);
                wr(BUFF_STATUS, 1);
                return Ok(None);
            }
            let err = if st & ST_STALL_REC != 0 {
                Some(Error::Stall)
            } else if st & ST_ERRORS != 0 {
                Some(Error::Timeout)
            } else if Self::speed().is_none() {
                Some(Error::Gone)
            } else if now_us() - t0 > TRANSACTION_US {
                Some(Error::Timeout)
            } else {
                None
            };
            if let Some(e) = err {
                wr(SIE_CTRL, SIE_BASE | SIE_STOP_TRANS);
                wr(EPX_BUF_CTRL, 0);
                wr(SIE_STATUS, ST_CLEAR);
                wr(BUFF_STATUS, 1);
                return Err(e);
            }
            // a bulk packet takes tens of microseconds: waited for here, not
            // a pass of core 1's loop (up to its millisecond tick) each
            if bulk.is_some() && now_us() - t0 < BULK_SPIN_US {
                continue;
            }
            yield_now().await;
        }
    }

    async fn setup(&mut self, t: Target, s: Setup) -> Result<(), Error> {
        let b = s.bytes();
        wr(SETUP_PACKET, u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
        wr(
            SETUP_PACKET + 4,
            u32::from_le_bytes([b[4], b[5], b[6], b[7]]),
        );
        self.transaction(t, SIE_SEND_SETUP, 8, false)
            .await
            .map(|_| ())
    }
}

impl Bus for RpBus {
    fn root(&mut self) -> Option<Speed> {
        Self::speed()
    }

    async fn reset_root(&mut self) -> Option<Speed> {
        // the controller times the reset itself (10 ms or more)
        wr(SIE_CTRL, SIE_BASE | SIE_RESET_BUS);
        self.delay_ms(50).await;
        Self::speed()
    }

    async fn control_in(&mut self, t: Target, s: Setup, buf: &mut [u8]) -> Result<usize, Error> {
        self.setup(t, s).await?;
        let want = buf.len().min(usize::from(s.length));
        let mps = usize::from(t.mps0);
        let mut got = 0;
        let mut data1 = true;
        while got < want {
            let n = self.transaction(t, SIE_RECEIVE_DATA, mps, data1).await?;
            let n = n.min(want - got).min(mps);
            for i in 0..n {
                // SAFETY: DPRAM, read a byte at a time
                buf[got + i] = unsafe { core::ptr::read_volatile((EPX_DATA + i) as *const u8) };
            }
            got += n;
            data1 = !data1;
            if n < mps {
                break;
            }
        }
        // the status stage: an empty OUT, DATA1
        self.transaction(t, SIE_SEND_DATA, 0, true).await?;
        Ok(got)
    }

    async fn control_out(&mut self, t: Target, s: Setup, data: &[u8]) -> Result<(), Error> {
        self.setup(t, s).await?;
        let mps = usize::from(t.mps0);
        let mut data1 = true;
        for chunk in data.chunks(mps) {
            for (i, &b) in chunk.iter().enumerate() {
                // SAFETY: DPRAM, written a byte at a time
                unsafe { core::ptr::write_volatile((EPX_DATA + i) as *mut u8, b) };
            }
            self.transaction(t, SIE_SEND_DATA, chunk.len(), data1)
                .await?;
            data1 = !data1;
        }
        // the status stage: an empty IN, DATA1
        self.transaction(t, SIE_RECEIVE_DATA, 0, true).await?;
        Ok(())
    }

    async fn delay_ms(&mut self, ms: u32) {
        let end = now_us() + u64::from(ms) * 1000;
        while now_us() < end {
            yield_now().await;
        }
    }

    fn pipes(&self) -> u8 {
        PIPES
    }

    fn pipe_open(&mut self, pipe: u8, t: Target, ep: u8, mps: u16, interval_ms: u8) {
        if !(1..=PIPES).contains(&pipe) {
            return;
        }
        let mps = mps.clamp(1, 64);
        self.mps[usize::from(pipe)] = mps;
        self.pid[usize::from(pipe)] = false;
        let pre = if t.preamble { INTEP_PREAMBLE } else { 0 };
        wr(
            int_addr_endp(pipe),
            u32::from(t.addr) | u32::from(ep & 0x0f) << 16 | pre,
        );
        let _ = INTEP_DIR_OUT; // IN pipes only
        let interval = u32::from(interval_ms.max(1)) - 1;
        wr(
            int_ep_ctrl(pipe),
            EP_ENABLE
                | EP_INT_PER_BUFF
                | EP_TYPE_INTERRUPT
                | interval << EP_INTERVAL_SHIFT
                | (int_data(pipe) - DPRAM) as u32,
        );
        wr(BUFF_STATUS, 1 << (2 * pipe));
        set_buf(
            int_buf_ctrl(pipe),
            BUF_LAST | BUF_AVAILABLE | u32::from(mps),
        );
        wr(INT_EP_CTRL + SET, 1 << pipe);
    }

    fn pipe_close(&mut self, pipe: u8) {
        if !(1..=PIPES).contains(&pipe) {
            return;
        }
        wr(INT_EP_CTRL + CLR, 1 << pipe);
        wr(int_ep_ctrl(pipe), 0);
        wr(int_buf_ctrl(pipe), 0);
        wr(int_addr_endp(pipe), 0);
        wr(BUFF_STATUS, 1 << (2 * pipe));
    }

    fn pipe_take(&mut self, pipe: u8, buf: &mut [u8]) -> Option<usize> {
        if !(1..=PIPES).contains(&pipe) || rd(BUFF_STATUS) & 1 << (2 * pipe) == 0 {
            return None;
        }
        wr(BUFF_STATUS, 1 << (2 * pipe));
        let n = ((rd(int_buf_ctrl(pipe)) & BUF_LEN) as usize).min(buf.len());
        for (i, b) in buf[..n].iter_mut().enumerate() {
            // SAFETY: DPRAM, the pipe's buffer, which the controller has
            // finished with (it is full)
            *b = unsafe { core::ptr::read_volatile((int_data(pipe) + i) as *const u8) };
        }
        let p = usize::from(pipe);
        self.pid[p] = !self.pid[p];
        let pid = if self.pid[p] { BUF_DATA1 } else { 0 };
        set_buf(
            int_buf_ctrl(pipe),
            BUF_LAST | pid | BUF_AVAILABLE | u32::from(self.mps[p]),
        );
        Some(n)
    }

    async fn bulk_in(
        &mut self,
        t: Target,
        ep: u8,
        data1: bool,
        buf: &mut [u8],
    ) -> Result<Option<usize>, Error> {
        let len = buf.len().min(64);
        let Some(n) = self
            .transaction_on(t, Some(ep), SIE_RECEIVE_DATA, len, data1)
            .await?
        else {
            return Ok(None);
        };
        let n = n.min(len);
        for (i, b) in buf[..n].iter_mut().enumerate() {
            // SAFETY: DPRAM, read a byte at a time
            *b = unsafe { core::ptr::read_volatile((EPX_DATA + i) as *const u8) };
        }
        Ok(Some(n))
    }

    async fn bulk_out(&mut self, t: Target, ep: u8, data1: bool, data: &[u8]) -> Result<(), Error> {
        let data = &data[..data.len().min(64)];
        for (i, &b) in data.iter().enumerate() {
            // SAFETY: DPRAM, written a byte at a time
            unsafe { core::ptr::write_volatile((EPX_DATA + i) as *mut u8, b) };
        }
        self.transaction_on(t, Some(ep), SIE_SEND_DATA, data.len(), data1)
            .await
            .map(|_| ())
    }
}

/// How long Linux sees eth0's link down when it changes hands between Wi-Fi
/// and USB Ethernet (long enough for its link watcher to see).
const HANDOVER_US: u64 = 2_000_000;

/// Who has eth0 (`io::WIRED`).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Wired {
    /// Wi-Fi (or nobody).
    Off,
    /// The adapter, since then: the link down until `HANDOVER_US` is up.
    Taking(u64),
    On,
    /// Wi-Fi's again from `HANDOVER_US` after then.
    Leaving(u64),
}

/// The USB Ethernet adapter, as Linux sees it.
struct NetOut {
    /// Whether there is one, and its link.
    present: bool,
    link: bool,
    mac: [u8; 6],
    wired: Wired,
    /// The receive ring's slot being filled, and the transmit ring's slot
    /// being sent.
    rx_tail: Option<u32>,
    tx_head: Option<u32>,
    /// A frame went to Linux, or its transmit ring got room.
    bell: bool,
}

/// The keys to Linux: the I/O area's keyboard ring. And the frames of a
/// USB Ethernet adapter: its frame rings.
pub struct IoKeys {
    attached: u32,
    net: NetOut,
    /// A mouse's motion not sent yet (the ring was busy): it is summed, so
    /// a mouse can't fill the ring and push keys out.
    held: Option<Held>,
    /// Each pad: what Linux was told and what it is to be told. A pad's
    /// state is absolute, so only its latest goes.
    pads: [Option<PadOut>; MAX_PADS],
    /// Bit n: device n has gone and Linux hasn't been told (the ring was
    /// full). It goes before anything else: a gone left out would leave
    /// its keys, or its pad's buttons, held in Linux.
    gone: u32,
}

#[derive(Clone, Copy)]
struct PadOut {
    /// Its device number.
    id: u8,
    caps: PadCaps,
    /// Linux has had its hello (since it last set `KBD_PADS`).
    told: bool,
    sent: PadState,
    want: PadState,
}

#[derive(Clone, Copy)]
struct Held {
    id: u8,
    buttons: u8,
    dx: i32,
    dy: i32,
    wheel: i32,
}

/// Mouse events go while this many slots are free (the last for keys).
const MOUSE_ROOM: u32 = 2;

impl IoKeys {
    /// The MAC address Linux's eth0 has (Wi-Fi's, or the adapter's when
    /// there is no Wi-Fi).
    fn linux_mac(&self) -> [u8; 6] {
        let (lo, hi) = (rd(io::NET_MAC_LO).to_le_bytes(), rd(io::NET_MAC_HI));
        [lo[0], lo[1], lo[2], lo[3], hi as u8, (hi >> 8) as u8]
    }

    /// eth0 to the adapter while it has a link, and back to Wi-Fi when it
    /// hasn't, with the link down for `HANDOVER_US` in between.
    fn hand_over(&mut self) {
        let want = self.net.present && self.net.link;
        let now = now_us();
        let next = match self.net.wired {
            Wired::Off if want => {
                io::WIRED.store(true, Ordering::Relaxed);
                wr(io::NET_LINK, 0);
                Wired::Taking(now)
            }
            Wired::Taking(_) if !want => Wired::Leaving(now),
            Wired::Taking(t) if now - t >= HANDOVER_US => {
                wr(io::NET_WIRED, 1);
                wr(io::NET_LINK, 1);
                Wired::On
            }
            Wired::On if !want => {
                // a frame half received is dropped with the slot unpublished
                self.net.rx_tail = None;
                self.net.tx_head = None;
                wr(io::NET_WIRED, 0);
                wr(io::NET_LINK, 0);
                Wired::Leaving(now)
            }
            Wired::Leaving(_) if want => Wired::Taking(now),
            Wired::Leaving(t) if now - t >= HANDOVER_US => {
                io::WIRED.store(false, Ordering::Relaxed);
                Wired::Off
            }
            w => w,
        };
        if want && next != Wired::Off && rd(io::NET_RADIO) == io::RADIO_ABSENT {
            // no Wi-Fi (none fitted, or it failed to start, maybe after the
            // adapter took eth0): eth0 takes the adapter's address (Linux
            // reads it when eth0 comes up)
            let m = self.net.mac;
            wr(io::NET_MAC_LO, u32::from_le_bytes([m[0], m[1], m[2], m[3]]));
            wr(io::NET_MAC_HI, u32::from_le_bytes([m[4], m[5], 0, 0]));
            fence(Ordering::SeqCst);
            wr(io::NET_RADIO, io::RADIO_USB);
        }
        if next != self.net.wired {
            self.net.wired = next;
            self.net.bell = true;
        }
    }

    pub const fn new() -> IoKeys {
        IoKeys {
            attached: 0,
            net: NetOut {
                present: false,
                link: false,
                mac: [0; 6],
                wired: Wired::Off,
                rx_tail: None,
                tx_head: None,
                bell: false,
            },
            held: None,
            pads: [None; MAX_PADS],
            gone: 0,
        }
    }

    /// Tells Linux of the devices gone while the ring was full, while
    /// there's room: true once all are told.
    fn flush_gone(&mut self) -> bool {
        while self.gone != 0 {
            if Self::room() == 0 {
                return false;
            }
            let kbd = self.gone.trailing_zeros() as u8;
            self.gone &= !(1 << kbd);
            self.push(kbd, io::KBD_GONE, &[0; 8]);
        }
        true
    }

    /// Free slots in the ring.
    fn room() -> u32 {
        io::KBD_SLOTS.saturating_sub(rd(io::KBD_TAIL).wrapping_sub(rd(io::KBD_HEAD)))
    }

    /// Tells Linux what the pads have that it hasn't heard, while there's
    /// room (as for a mouse, the last slot is for keys): the hello first,
    /// then the axes and the rest, each if it changed. Until Linux takes
    /// pads (`KBD_PADS`, set when its driver starts, which throws away
    /// what was queued before), nothing, and each pad's hello waits.
    fn flush_pads(&mut self) {
        if !self.flush_gone() {
            return;
        }
        if rd(io::KBD_PADS) == 0 {
            for p in self.pads.iter_mut().flatten() {
                p.told = false;
                p.sent = PadState::default();
            }
            return;
        }
        for i in 0..MAX_PADS {
            let Some(mut p) = self.pads[i] else { continue };
            let id = p.id;
            if !p.told {
                if Self::room() < MOUSE_ROOM {
                    return;
                }
                let c = &p.caps;
                let mut b = [0u8; 12];
                b[..PAD_AXES].copy_from_slice(&c.codes);
                b[8] = c.nbuttons;
                b[9] = u8::from(c.gamepad) | u8::from(c.hat) << 1;
                b[10..12].copy_from_slice(&c.product.to_le_bytes());
                self.push_slot(
                    u32::from(id) | io::KBD_PAD_HELLO << 8 | u32::from(c.vendor) << 16,
                    &b,
                );
                p.told = true;
            }
            if p.want.axes[..6] != p.sent.axes[..6] {
                if Self::room() < MOUSE_ROOM {
                    self.pads[i] = Some(p);
                    return;
                }
                let mut b = [0u8; 12];
                for (k, a) in p.want.axes[..6].iter().enumerate() {
                    b[2 * k..2 * k + 2].copy_from_slice(&a.to_le_bytes());
                }
                self.push_slot(u32::from(id) | io::KBD_PAD_AXES << 8, &b);
                p.sent.axes[..6].copy_from_slice(&p.want.axes[..6]);
            }
            let (w, s) = (&p.want, &p.sent);
            if w.buttons != s.buttons
                || w.axes[6..] != s.axes[6..]
                || (w.hat_x, w.hat_y) != (s.hat_x, s.hat_y)
            {
                if Self::room() < MOUSE_ROOM {
                    self.pads[i] = Some(p);
                    return;
                }
                let mut b = [0u8; 12];
                b[..4].copy_from_slice(&w.buttons.to_le_bytes());
                b[4..6].copy_from_slice(&w.axes[6].to_le_bytes());
                b[6..8].copy_from_slice(&w.axes[7].to_le_bytes());
                b[8] = w.hat_x as u8;
                b[9] = w.hat_y as u8;
                self.push_slot(u32::from(id) | io::KBD_PAD_KEYS << 8, &b);
                p.sent = p.want;
            }
            self.pads[i] = Some(p);
        }
    }

    /// Sends the held motion while there's room: in pieces a byte can
    /// carry; what doesn't fit waits for the next call.
    fn flush(&mut self) {
        if !self.flush_gone() {
            return;
        }
        while let Some(mut h) = self.held {
            if io::KBD_SLOTS.saturating_sub(rd(io::KBD_TAIL).wrapping_sub(rd(io::KBD_HEAD)))
                < MOUSE_ROOM
            {
                return;
            }
            let take = |v: &mut i32| {
                let t = (*v).clamp(-127, 127);
                *v -= t;
                t as i8 as u8
            };
            let r = [
                h.buttons,
                take(&mut h.dx),
                take(&mut h.dy),
                take(&mut h.wheel),
                0,
                0,
                0,
                0,
            ];
            self.push(h.id, io::KBD_MOUSE, &r);
            self.held = (h.dx != 0 || h.dy != 0 || h.wheel != 0).then_some(h);
        }
    }

    fn push(&mut self, kbd: u8, kind: u32, report: &[u8; 8]) {
        let mut b = [0u8; 12];
        b[..8].copy_from_slice(report);
        self.push_slot(u32::from(kbd) | kind << 8, &b);
    }

    /// An event: the slot's first word, then its 12 bytes.
    fn push_slot(&mut self, w0: u32, b: &[u8; 12]) {
        let tail = rd(io::KBD_TAIL);
        if tail.wrapping_sub(rd(io::KBD_HEAD)) >= io::KBD_SLOTS {
            wr(io::KBD_DROPS, rd(io::KBD_DROPS).wrapping_add(1));
            io::ring_other(io::BELL_KBD);
            return;
        }
        let slot = io::KBD_RING + (tail % io::KBD_SLOTS) as usize * io::KBD_SLOT;
        wr(slot, w0);
        for (k, w) in b.chunks_exact(4).enumerate() {
            wr(
                slot + 4 + 4 * k,
                u32::from_le_bytes([w[0], w[1], w[2], w[3]]),
            );
        }
        fence(Ordering::SeqCst);
        wr(io::KBD_TAIL, tail.wrapping_add(1));
        io::ring_other(io::BELL_KBD);
    }
}

impl Keys for IoKeys {
    fn report(&mut self, kbd: u8, report: &[u8; 8]) {
        if self.attached & 1 << kbd == 0 {
            self.attached |= 1 << kbd;
            wr(io::KBD_ATTACHED, self.attached.count_ones());
        }
        // a gone not told yet goes first (a keyboard now in its place
        // would otherwise have its keys let go by it)
        self.flush_gone();
        self.push(kbd, io::KBD_REPORT, report);
    }
    fn mouse(&mut self, id: u8, m: &usbhost::hid::Motion) {
        // another mouse, or the buttons changed: what's held goes first
        if self
            .held
            .is_some_and(|h| h.id != id || h.buttons != m.buttons)
        {
            self.flush();
        }
        // what's still held (the ring is full) takes the buttons as they
        // are now, and the motion summed; an event with no motion still
        // goes (`flush` sends one at least), for its buttons
        let h = self.held.get_or_insert(Held {
            id,
            buttons: m.buttons,
            dx: 0,
            dy: 0,
            wheel: 0,
        });
        h.id = id;
        h.buttons = m.buttons;
        h.dx = h.dx.saturating_add(m.dx);
        h.dy = h.dy.saturating_add(m.dy);
        h.wheel = h.wheel.saturating_add(m.wheel);
        self.flush();
    }
    fn pad_hello(&mut self, id: u8, caps: &PadCaps) {
        // its place (again, if it was here), or a free one (the host keeps
        // no more pads than this)
        let at = self
            .pads
            .iter()
            .position(|p| p.is_some_and(|p| p.id == id))
            .or_else(|| self.pads.iter().position(Option::is_none));
        if let Some(at) = at {
            self.pads[at] = Some(PadOut {
                id,
                caps: *caps,
                told: false,
                sent: PadState::default(),
                want: PadState::default(),
            });
        }
        self.flush_pads();
    }
    fn pad(&mut self, id: u8, s: &PadState) {
        if let Some(p) = self.pads.iter_mut().flatten().find(|p| p.id == id) {
            p.want = *s;
        }
        self.flush_pads();
    }
    fn idle(&mut self) {
        self.flush();
        self.flush_pads();
        self.hand_over();
        if core::mem::take(&mut self.net.bell) {
            io::ring_other(io::BELL_NET);
        }
    }
    fn net_up(&mut self, mac: [u8; 6]) {
        self.net.present = true;
        self.net.link = false;
        self.net.mac = mac;
    }
    fn net_link(&mut self, up: bool) {
        self.net.link = up;
    }
    fn net_mac(&mut self) -> Option<[u8; 6]> {
        // published once Wi-Fi is up (or an adapter gave eth0 its own)
        matches!(rd(io::NET_RADIO), io::RADIO_UP | io::RADIO_USB).then(|| self.linux_mac())
    }
    fn net_gone(&mut self) {
        self.net.present = false;
        self.net.link = false;
        self.net.rx_tail = None;
        self.net.tx_head = None;
    }
    fn net_rx_room(&mut self) -> bool {
        self.net.wired == Wired::On && io::RX.has_room()
    }
    fn net_rx(&mut self, off: usize, data: &[u8]) -> bool {
        if self.net.wired != Wired::On {
            return false;
        }
        // the adapter passes everything: unicast to anyone else stops here
        if off == 0 && data.len() >= 6 && data[0] & 1 == 0 && data[..6] != self.linux_mac() {
            return false;
        }
        self.net.rx_tail = io::RX.write_tail(off, data);
        self.net.rx_tail.is_some()
    }
    fn net_rx_done(&mut self, len: usize) {
        if let Some(t) = self.net.rx_tail.take() {
            io::RX.commit_tail(t, len);
            self.net.bell = true;
        }
    }
    fn net_tx(&mut self, off: usize, buf: &mut [u8]) -> Option<(usize, usize)> {
        if self.net.wired != Wired::On {
            return None;
        }
        let (len, copied, head) = io::TX.read_head_chunk(off, buf)?;
        self.net.tx_head = Some(head);
        Some((len, copied))
    }
    fn net_tx_done(&mut self) {
        if let Some(h) = self.net.tx_head.take() {
            io::TX.release_head(h);
            if rd(io::NET_TX_WAKE) != 0 {
                wr(io::NET_TX_WAKE, 0);
                self.net.bell = true;
            }
        }
    }
    fn port(&mut self, hub: u8, port: u8, status: u16, outcome: u8) {
        let n = rd(io::USB_PORTS_DONE);
        let e = io::USB_PORTS + (n as usize % io::USB_PORTS_N) * 8;
        wr(
            e,
            u32::from(hub) | u32::from(port) << 8 | u32::from(outcome) << 16,
        );
        wr(e + 4, u32::from(status));
        wr(io::USB_PORTS_DONE, n.wrapping_add(1));
    }
    fn device(&mut self, slot: usize, info: Option<&DevInfo>) {
        if slot >= io::USB_DEVS_N {
            return;
        }
        let w = match info {
            Some(d) => [
                u32::from(d.vendor) | u32::from(d.product) << 16,
                u32::from(d.addr)
                    | u32::from(d.class[0]) << 8
                    | u32::from(d.class[1]) << 16
                    | u32::from(d.class[2]) << 24,
                u32::from(d.configs) | u32::from(d.ifaces) << 8 | u32::from(d.low_speed) << 16,
                u32::from_le_bytes([d.iface[0][0], d.iface[1][0], d.iface[2][0], d.iface[3][0]]),
            ],
            None => [0; 4],
        };
        for (i, w) in w.into_iter().enumerate() {
            wr(io::USB_DEVS + slot * io::USB_DEV + i * 4, w);
        }
    }
    fn gone(&mut self, kbd: u8) {
        if self.held.is_some_and(|h| h.id == kbd) {
            self.held = None;
        }
        for p in self.pads.iter_mut() {
            if p.is_some_and(|p| p.id == kbd) {
                *p = None;
            }
        }
        self.attached &= !(1 << kbd);
        wr(io::KBD_ATTACHED, self.attached.count_ones());
        // never dropped: kept until there's room (`flush_gone`)
        self.gone |= 1 << kbd;
        self.flush_gone();
    }
    fn leds(&mut self) -> u8 {
        rd(io::KBD_LEDS) as u8
    }
}

/// Polls `f` once (core 1's loop, like the radio's driver: no executor,
/// so no waker; the loop comes back every millisecond at most).
pub fn poll_once<F: Future>(f: Pin<&mut F>) {
    let mut cx = Context::from_waker(Waker::noop());
    let _ = f.poll(&mut cx);
}
