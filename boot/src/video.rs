//! The HDMI glass terminal's hardware: the HSTX on GP12-19 sending DVI
//! (TMDS) of Linux's text grid, the lines made by PIO0's SM1 from a stream
//! of words core 1 writes (`glass::pio`).
//!
//! - **Core 0** (`start`, before core 1 and Linux): clk_hstx from clk_sys
//!   (the mode's divider), the HSTX's lanes and RGB565 encoder, the pins,
//!   the display area (`glass::area`) with its blanking lines and DMA
//!   list, the two DMA channels (`glass::list`) that feed the HSTX whole
//!   frames, and SM1 with its program.
//! - **Core 1** (`core1_start`, then `nmi`): the data channel's blocks
//!   raise DMA_IRQ_0, which on core 1 is its NMI (EPPB NMI_MASK0), so it
//!   runs whatever core 1 is doing: in `wfi` with PRIMASK set (its loop's
//!   way of sleeping), parked while Linux writes flash, or in the radio's
//!   driver. Each writes the stream words of the eight lines due two
//!   blocks on into a ring (`area::STREAM`), which DMA channel `CH_Y`
//!   feeds SM1, endlessly; the frame list reads the lines from SM1's RX
//!   FIFO. The handler, what is inlined into it, its vector table and its
//!   data are all in SRAM: nothing in it reads flash.
//!
//! Or a framebuffer (`glass::fb`), while Linux's owner word says so: from
//! the next frame's front porch the list sends its lines from two buffers,
//! which the handler fills from the framebuffer through a table, a block
//! of four lines at a time, and the stream's path is idle.
//!
//! The radio has PIO0's SM0 and its instructions 24-31 (wifi.rs); the text
//! path's program is at 0. PIO1 and PIO2 are Linux's.
//!
//! The mode must match clk_sys (`glass::mode`: setup sets the CPU speed from
//! it); after failed boots the stub runs at the stock speed and the display
//! stays off. Linux changes the mode, or turns the display off and on
//! again (`poll`): all the modes have the same CPU speed.

use core::ptr::{addr_of, addr_of_mut};
use core::sync::atomic::{AtomicBool, Ordering, fence};

use crate::io::{rd, wr};
use crate::pins;
use glass::fb::{self, Format};
use glass::mode::Mode;
use glass::render::{LINES_PER_BLOCK, Screen};
use glass::{area, hstx, list};

/// PIO0's SM1 and the stream's channel.
mod p {
    use glass::hstx::HEADER_WORDS;
    pub const PIO0: usize = 0x5020_0000;
    pub const CTRL: usize = PIO0;
    /// PIO0's reset bit; the radio has already taken it out of reset.
    pub const RESET_PIO: u32 = 1 << 11;
    pub const TXF1: u32 = (PIO0 + 0x014) as u32;
    pub const RXF1: u32 = (PIO0 + 0x024) as u32;
    pub const INSTR_MEM: usize = PIO0 + 0x048;
    pub const SM1_CLKDIV: usize = PIO0 + 0x0e0;
    pub const SM1_EXECCTRL: usize = PIO0 + 0x0e4;
    pub const SM1_SHIFTCTRL: usize = PIO0 + 0x0e8;
    pub const SM1_INSTR: usize = PIO0 + 0x0f0;
    pub const SM1_PINCTRL: usize = PIO0 + 0x0f4;
    pub const SM1_EN: u32 = 1 << 1;
    pub const SM1_RESTART: u32 = 1 << 5;
    pub const FJOIN_RX: u32 = 1 << 31;
    pub const FSTAT: usize = PIO0 + 0x004;
    pub const FDEBUG: usize = PIO0 + 0x008;
    pub const FSTAT_RXEMPTY1: u32 = 1 << 9;
    pub const FDEBUG_RXUNDER1: u32 = 1 << 9;
    pub const SET: usize = 0x2000;
    pub const CLR: usize = 0x3000;
    /// The stream's channel (0 and 1 the frame's, 2 the radio's, 3 and 4
    /// the SD card's, 12-15 Linux's).
    pub const CH_Y: u32 = 5;
    pub const DREQ_PIO0_TX1: u32 = 1;
    pub const RING_WORDS: usize = glass::area::STREAM_BYTES / 4;
    const _: () =
        assert!((super::BASE + glass::area::STREAM).is_multiple_of(glass::area::STREAM_BYTES));
    /// MODE ENDLESS (a count of 0 would end the channel at once, endless or not).
    pub const TRANS_ENDLESS: u32 = 0xf << 28 | 1;

    /// Core 1's (and core 0's in `run` before core 1 starts).
    pub struct State {
        /// Where the next stream word goes (free-running, from the frame's start).
        pub pos: usize,
        /// `CH_Y` runs this frame.
        pub y_on: bool,
        /// The cell width SM1 is set up for, this frame.
        pub cw: usize,
        pub hdr: [u32; HEADER_WORDS],
    }
    pub static mut STATE: State = State {
        pos: 0,
        y_on: false,
        cw: 8,
        hdr: [0; HEADER_WORDS],
    };
}

const RESETS: usize = 0x4002_0000;
const RESET_DONE: usize = RESETS + 0x08;
const RESET_DMA: u32 = 1 << 2;
const RESET_HSTX: u32 = 1 << 3;
const SET: usize = 0x2000;
const CLR: usize = 0x3000;

const CLK_HSTX_CTRL: usize = 0x4001_0054;
const CLK_HSTX_DIV: usize = 0x4001_0058;
const CLK_ENABLE: u32 = 1 << 11;

const HSTX_CTRL: usize = 0x400c_0000;
const HSTX_CSR: usize = HSTX_CTRL;
const HSTX_BIT0: usize = HSTX_CTRL + 0x04;
const HSTX_EXPAND_SHIFT: usize = HSTX_CTRL + 0x24;
const HSTX_EXPAND_TMDS: usize = HSTX_CTRL + 0x28;
const HSTX_FIFO_WRITE: u32 = 0x5060_0004;

const XIP_STREAM_CTR: usize = 0x400c_8018;

const DMA: usize = 0x5000_0000;
const READ_ADDR: usize = 0x00;
const WRITE_ADDR: usize = 0x04;
const TRANS_COUNT: usize = 0x08;
const CTRL_TRIG: usize = 0x0c;
const AL1_CTRL: usize = 0x10;
const DMA_INTE0: usize = DMA + 0x404;
const DMA_INTS0: usize = DMA + 0x40c;
const DMA_CHAN_ABORT: usize = DMA + 0x464;

const BUSCTRL_PRIORITY: usize = 0x4006_8000;
const PRIORITY_DMA_R: u32 = 1 << 8;
const PRIORITY_DMA_W: u32 = 1 << 12;

const EPPB_NMI_MASK0: usize = 0xe008_0000;
const VTOR: usize = 0xe000_ed08;
const IRQ_DMA_0: u32 = 10;
const FUNC_HSTX: u32 = 0;
/// Pad drive: 4 mA, slow slew (pins::set_pad), the pads' reset state and
/// what the SDK's DVI example runs with. 8 mA with fast slew radiated
/// enough at 348 MHz's clocks (each a divisor of 2436 MHz, Wi-Fi channel
/// 5-6) that the radio couldn't find the network.
const DRIVE: u32 = 1;
const SLEW_FAST: bool = false;

const fn ch(n: u32, off: usize) -> usize {
    DMA + 0x40 * n as usize + off
}

const BASE: usize = area::BASE as usize;

/// The mode the display runs, in SRAM for the handler (`MODES` is in flash).
static mut MODE: Mode = glass::mode::MODES[0];
/// How long the handler may draw for, in µs: seven eighths of a block's
/// time. A font too slow for the mode then shows black lines instead of
/// taking all of core 1 (its loop runs the radio, the SD card and the
/// console in the time the handler leaves).
static mut BUDGET_US: u32 = 0;
/// The HDMI pins and clk_sys, from `start`.
static mut PINS: [u8; 4] = [0; 4];
static mut SYS_HZ: u32 = 0;
/// The DMA feeds the HSTX: the handler draws (false while `poll` changes
/// the mode, or with the display off).
static mut RUNNING: bool = false;
/// Frames shown, kept here and copied to the area's header.
static mut FRAMES: u32 = 0;
/// The NMI found a frame out of step: core 1's loop (`poll`) restarts the
/// display. Not the NMI itself: `stop` and `run` are in flash, which the
/// NMI may not touch (it runs while Linux writes flash).
static RESTART: AtomicBool = AtomicBool::new(false);
/// The framebuffer the list shows (None: the text's list), since a front porch.
static mut SHOWN: Option<Format> = None;
/// The framebuffer shown this frame: its offset from `area::FB` (`fb::show_at`).
static mut SHOW_AT: usize = 0;
/// The pointer drawn this frame.
static mut POINTER: fb::Pointer = fb::Pointer::NONE;
/// The palette words the framebuffer's table was last made from (core 1's).
static mut LUT_PALETTE: [u32; 8] = [0; 8];
/// What each framebuffer line has around its pixels in this mode (`fb::line_frame`).
static mut LINE_HEAD: [u32; fb::PIXELS_AT] = [0; fb::PIXELS_AT];
static mut LINE_TAIL: [u32; 2] = [0; 2];
/// The block the last NMI drew for (`usize::MAX`: none yet).
static mut LAST_TARGET: usize = usize::MAX;
/// How many times the NMI reads the control channel waiting for it to
/// move on from the last target (it takes a few cycles to start).
const STALE_READS: u32 = 256;

// Debug counters, in spare shared words at 0xd0 (DEBUG, not for merge):
// 0 late blocks, 1 longest draw (µs), 2 blocks cut short (BUDGET_US) or
// whose wait hit STALE_READS,
// 3 blocks drawn, 4 total µs drawing, 5..7 draws < 128 µs, < 254 µs, more,
// 8 restarts of the PIO path (a frame out of step).
const DBG_OFF: usize = 0xd0;
const TIMERAWL: usize = 0x400b_0028;
static mut DBG: [u32; 10] = [0; 10];
#[inline(always)]
fn dbg_put(d: &[u32; 10], i: usize) {
    wr(BASE + DBG_OFF + 4 * i, d[i]);
}

/// Where the DMA list and its parts are.
#[inline(always)]
fn addrs() -> list::Addrs {
    list::Addrs {
        list: (BASE + area::LIST) as u32,
        blank: (BASE + area::BLANK) as u32,
        wrap: (BASE + area::WRAP) as u32,
        hstx_fifo: HSTX_FIFO_WRITE,
        ctrl_read_addr: ch(list::CH_CTRL, READ_ADDR) as u32,
    }
}

#[inline(always)]
fn wr_words(at: usize, words: &[u32]) {
    for (i, &w) in words.iter().enumerate() {
        wr(at + 4 * i, w);
    }
}

/// Whether mode `m` can run: clk_sys is its speed and the area has room.
fn fits(m: &Mode, sys_hz: u32) -> bool {
    sys_hz == m.cpu_khz * 1000 && list::blocks(m) <= area::LIST_MAX_BLOCKS
}

/// Start the display in mode `m` (`display`: its config number) on the HDMI
/// `pins` (+ pins of CK, D0, D1, D2), if clk_sys is the mode's. Core 0,
/// before core 1 runs; the area is Linux's to draw in from here, and core
/// 1 changes the mode when Linux asks (`poll`).
pub fn start(m: &'static Mode, display: u8, pins: [u8; 4], sys_hz: u32) -> bool {
    if !fits(m, sys_hz) || hstx::check_pins(pins).is_err() {
        return false;
    }
    // SAFETY: core 0, before core 1 runs: nothing else reads them yet.
    unsafe {
        *addr_of_mut!(PINS) = pins;
        *addr_of_mut!(SYS_HZ) = sys_hz;
    }
    wr(RESETS + CLR, RESET_DMA | RESET_HSTX);
    while rd(RESET_DONE) & (RESET_DMA | RESET_HSTX) != RESET_DMA | RESET_HSTX {}

    // the area: all of it zero (black lines, no text, no request)
    for a in (BASE..BASE + area::SIZE as usize).step_by(4) {
        wr(a, 0);
    }
    wr(BASE + area::MODES_OFF, glass::mode::MODES.len() as u32);
    for (i, md) in glass::mode::MODES.iter().enumerate() {
        wr(
            BASE + area::MODES_OFF + 4 + 8 * i,
            md.width() as u32 | (md.height() as u32) << 16,
        );
        wr(BASE + area::MODES_OFF + 8 + 8 * i, md.refresh_mhz());
    }
    // the DMA first on the bus: a late word is a broken line
    wr(
        BUSCTRL_PRIORITY,
        rd(BUSCTRL_PRIORITY) | PRIORITY_DMA_R | PRIORITY_DMA_W,
    );
    // the frames start in core1_start, once core 1 takes the NMI
    run(m, display, false);

    // the header Linux reads; the magic last
    wr(BASE + area::VERSION_OFF, area::VERSION);
    fence(Ordering::SeqCst);
    wr(
        BASE + area::FEATURES_OFF,
        area::FEATURE_FLIP
            | area::FEATURE_POINTER
            | area::FEATURE_COPY
            | area::FEATURE_DEPTH8
            | area::FEATURE_TALL8
            | area::FEATURE_DEPTH1,
    );
    wr(BASE + area::MAGIC_OFF, area::MAGIC);
    true
}

/// Run mode `m` (it `fits`), from a stopped display: clk_hstx, the
/// blanking lines, the DMA list, SM1, the HSTX and its pins, then (`go`)
/// the DMA. Core 0 from `start`, or core 1 from `poll` and the handler
/// (the handler is off then: `RUNNING`).
fn run(m: &'static Mode, display: u8, go: bool) {
    let (w, h) = (m.width(), m.height());
    let block_us = (LINES_PER_BLOCK as u64 * u64::from(m.h.total()) * 1_000_000
        / u64::from(m.pixel_hz())) as u32;
    // SAFETY: the handler doesn't run (core 1 before `core1_start`, or
    // `RUNNING` false), so these are ours.
    let pins = unsafe {
        *addr_of_mut!(MODE) = *m;
        *addr_of_mut!(BUDGET_US) = block_us * 7 / 8;
        *addr_of_mut!(LAST_TARGET) = usize::MAX;
        *addr_of_mut!(SHOWN) = None;
        let (head, tail) = fb::line_frame(m);
        *addr_of_mut!(LINE_HEAD) = head;
        *addr_of_mut!(LINE_TAIL) = tail;
        *addr_of!(PINS)
    };

    // clk_hstx = clk_sys / div (AUXSRC 0), changed only while it is stopped
    wr(CLK_HSTX_CTRL, 0);
    for _ in 0..64 {
        cortex_m::asm::nop();
    }
    wr(CLK_HSTX_DIV, u32::from(m.hstx_div) << 16);
    wr(CLK_HSTX_CTRL, CLK_ENABLE);

    let off_line = hstx::blank_line(m, false);
    let on_line = hstx::blank_line(m, true);
    for i in 0..area::BLANK_OFF_LINES {
        wr_words(BASE + area::BLANK + 4 * hstx::BLANK_WORDS * i, &off_line);
    }
    for i in 0..area::BLANK_ON_LINES {
        wr_words(
            BASE + area::BLANK + 4 * hstx::BLANK_WORDS * (area::BLANK_OFF_LINES + i),
            &on_line,
        );
    }
    wr_words(BASE + area::BLACK, &fb::black_line(m));
    let a = addrs();
    // SAFETY: the list's room in the area (`fits`).
    let blocks = unsafe {
        core::slice::from_raw_parts_mut((BASE + area::LIST) as *mut [u32; 4], list::blocks(m))
    };
    list::build(m, &a, p::RXF1, blocks);
    pio_setup(hstx::active_header(m));
    wr(BASE + area::WRAP, a.list);
    wr(BASE + area::SIZE_OFF, w as u32 | (h as u32) << 16);
    wr(BASE + area::MODE_OFF, u32::from(display));

    // the HSTX: lanes on the pins, the RGB565 encoder, then on
    wr(HSTX_CSR, 0);
    for (i, &b) in hstx::bit_regs(pins).iter().enumerate() {
        wr(HSTX_BIT0 + 4 * i, b);
    }
    wr(HSTX_EXPAND_SHIFT, hstx::EXPAND_SHIFT);
    wr(HSTX_EXPAND_TMDS, hstx::EXPAND_TMDS);
    wr(HSTX_CSR, hstx::CSR);
    for p in hstx::FIRST_PIN..hstx::FIRST_PIN + hstx::PINS {
        pins::set_function(p, FUNC_HSTX);
        pins::set_pad(p, DRIVE, SLEW_FAST, false);
    }

    wr(ch(list::CH_DATA, AL1_CTRL), 0);
    wr(ch(list::CH_CTRL, READ_ADDR), a.list);
    wr(
        ch(list::CH_CTRL, WRITE_ADDR),
        ch(list::CH_DATA, AL1_CTRL) as u32,
    );
    wr(ch(list::CH_CTRL, TRANS_COUNT), 4);
    wr(DMA_INTS0, 1 << list::CH_DATA);
    // SAFETY: as above; the handler may run from here.
    unsafe { *addr_of_mut!(RUNNING) = true };
    fence(Ordering::SeqCst);
    wr(DMA_INTE0, rd(DMA_INTE0) | 1 << list::CH_DATA);
    if go {
        go_frames();
    }
}

/// The frame list from its start (`run` set it up).
fn go_frames() {
    wr(ch(list::CH_CTRL, CTRL_TRIG), list::CTRL_CHANNEL);
}

/// PIO0 SM1 with the text path's program, stopped, at `reload`. Its
/// program goes at 0 (the radio's is at 24, wifi.rs).
fn pio_setup(header: [u32; hstx::HEADER_WORDS]) {
    use glass::pio;
    // SAFETY: the handler doesn't run (the callers': `RUNNING` false or
    // core 1 not started), so the state is ours.
    let st = unsafe { &mut *addr_of_mut!(p::STATE) };
    *st = p::State {
        pos: 0,
        y_on: false,
        cw: 8,
        hdr: header,
    };
    y_stop();
    wr(RESETS + CLR, p::RESET_PIO);
    while rd(RESET_DONE) & p::RESET_PIO == 0 {}
    wr(p::CTRL + p::CLR, p::SM1_EN);
    for (i, &c) in pio::PROGRAM.iter().enumerate() {
        wr(p::INSTR_MEM + 4 * i, u32::from(c));
    }
    wr(p::SM1_CLKDIV, 1 << 16);
    wr(p::SM1_EXECCTRL, pio::WRAP_TOP << 12 | pio::WRAP_BOTTOM << 7);
    wr(p::SM1_PINCTRL, 0);
    sm_restart(8);
    wr(p::FDEBUG, p::FDEBUG_RXUNDER1);
}

/// SM1 stopped, its FIFOs emptied (FJOIN changed and back), set up for
/// cells `cw` wide, restarted at `reload` and running.
#[inline(always)]
fn sm_restart(cw: usize) {
    wr(p::CTRL + p::CLR, p::SM1_EN);
    wr(p::SM1_SHIFTCTRL, glass::pio::shiftctrl(cw) | p::FJOIN_RX);
    wr(p::SM1_SHIFTCTRL, glass::pio::shiftctrl(cw));
    wr(p::CTRL + p::SET, p::SM1_RESTART);
    wr(p::SM1_INSTR, glass::pio::START);
    wr(p::CTRL + p::SET, p::SM1_EN);
}

/// The stream's channel stopped.
#[inline(always)]
fn y_stop() {
    // RP2350-E5: disabled before the abort
    wr(ch(p::CH_Y, AL1_CTRL), list::chain_to(p::CH_Y));
    wr(DMA_CHAN_ABORT, 1 << p::CH_Y);
    while rd(DMA_CHAN_ABORT) & 1 << p::CH_Y != 0 {}
}

/// The stream's channel from the ring's start, for ever, paced by SM1.
#[inline(always)]
fn y_start() {
    wr(ch(p::CH_Y, READ_ADDR), (BASE + area::STREAM) as u32);
    wr(ch(p::CH_Y, WRITE_ADDR), p::TXF1);
    wr(ch(p::CH_Y, TRANS_COUNT), p::TRANS_ENDLESS);
    wr(
        ch(p::CH_Y, CTRL_TRIG),
        list::EN
            | list::HIGH_PRIORITY
            | list::SIZE_WORD
            | list::INCR_READ
            | list::ring_size(area::STREAM_BITS)
            | list::chain_to(p::CH_Y)
            | list::treq(p::DREQ_PIO0_TX1)
            | list::IRQ_QUIET,
    );
}

/// The NMI's work: between frames (the front porch done) the stream starts
/// over; for an active part, its lines as stream words.
#[inline(always)]
fn pio_nmi(m: &'static Mode, target: usize, dbg: &mut [u32; 10], list_addr: u32) {
    use glass::pio::{self, Out};
    let (w, h) = (m.width(), m.height());
    // SAFETY: the area (SRAM): the part Linux writes, read only here.
    let shared =
        unsafe { core::slice::from_raw_parts(BASE as *const u32, area::SHARED as usize / 4) };
    let screen = Screen::from_shared(shared, w, h);
    // SAFETY: core 1's (the NMI doesn't nest); `run` set it before.
    let st = unsafe { &mut *addr_of_mut!(p::STATE) };
    if target == list::FIRST_ACTIVE - 1 {
        // No line of the PIO's is being sent. A frame that came out short
        // (the FIFO read empty) or long (words left over) sent the HSTX
        // words out of step, which it doesn't recover from (core 1 missed
        // its blocks: a debugger's halt, say): core 1's loop starts the
        // display again (`poll`).
        let under = rd(p::FDEBUG) & p::FDEBUG_RXUNDER1 != 0;
        let left = rd(p::FSTAT) & p::FSTAT_RXEMPTY1 == 0;
        wr(p::FDEBUG, p::FDEBUG_RXUNDER1);
        if (under || left) && !RESTART.swap(true, Ordering::Relaxed) {
            dbg[8] += 1;
            dbg_put(dbg, 8);
        }
        // start the stream over, with the cell width of the frame to come
        y_stop();
        st.cw = screen.text.map_or(8, |t| t.cw);
        sm_restart(st.cw);
        st.pos = 0;
        st.y_on = false;
        return;
    }
    let Some(k) = list::active_part(m, target) else {
        return;
    };
    // a font change mid-frame: black until the next frame sets SM1 up for
    // it; a font too narrow for the mode's speed: black (`pio::keeps_up`)
    let fits = screen
        .text
        .is_none_or(|t| t.cw == st.cw && pio::keeps_up(t.cw, m.hstx_div));
    // the most words a line can take, and the halt
    let need = screen
        .text
        .map_or(pio::PATTERN_LINE_WORDS, |t| pio::max_line_words(t.cols))
        + 1;
    let ring = BASE + area::STREAM;
    let mut out = Out {
        buf: ring as *mut u32,
        mask: p::RING_WORDS - 1,
        pos: st.pos,
    };
    let t0 = rd(TIMERAWL);
    // SAFETY: written once, before the display started.
    let budget = unsafe { *addr_of!(BUDGET_US) };
    let mut over = false;
    let mut short = false;
    for i in 0..LINES_PER_BLOCK {
        // the words the stream's channel hasn't read yet
        let unread = if st.y_on {
            let at = (rd(ch(p::CH_Y, READ_ADDR)) as usize).wrapping_sub(ring) / 4;
            out.pos.wrapping_sub(at) & (p::RING_WORDS - 1)
        } else {
            out.pos
        };
        let room = p::RING_WORDS - 1 - unread;
        over = over || rd(TIMERAWL).wrapping_sub(t0) > budget;
        short = short || room < need;
        if over || short || !fits {
            pio::black_line(w, &st.hdr, &mut out);
        } else {
            screen.stream_line(w, h, k * LINES_PER_BLOCK + i, &st.hdr, &mut out);
        }
    }
    if k + 1 == list::active_blocks(m) {
        out.put(pio::HALT);
    }
    st.pos = out.pos;
    core::sync::atomic::fence(core::sync::atomic::Ordering::Release);
    if !st.y_on {
        y_start();
        st.y_on = true;
    }
    if over || short {
        dbg[2] += 1;
        dbg_put(dbg, 2);
    }
    let us = rd(TIMERAWL).wrapping_sub(t0);
    dbg[1] = dbg[1].max(us);
    dbg[3] += 1;
    dbg[4] = dbg[4].wrapping_add(us);
    dbg[if us < 128 {
        5
    } else if us < 254 {
        6
    } else {
        7
    }] += 1;
    for i in [1, 3, 4, 5, 6, 7] {
        dbg_put(dbg, i);
    }
    if list::target(rd(ch(list::CH_CTRL, READ_ADDR)), list_addr) != target {
        dbg[0] += 1;
        dbg_put(dbg, 0);
    }
}

/// Between frames (the front porch done, the stream's path started over):
/// the framebuffer from the next frame, or the text, as the owner word now
/// says. A change rewrites the list's active part, which the DMA reaches
/// after the sync and the back porch.
#[inline(always)]
fn frame_start(m: &'static Mode) {
    let want = if rd(BASE + area::OWNER_OFF) == area::OWNER_FB {
        Format::from_word(rd(BASE + area::FB_FORMAT_OFF)).filter(|f| f.fits(m))
    } else {
        None
    };
    // SAFETY: core 1's own statics (the NMI doesn't nest); `run` set them.
    let (shown, head, tail) = unsafe {
        (
            &mut *addr_of_mut!(SHOWN),
            &*addr_of!(LINE_HEAD),
            &*addr_of!(LINE_TAIL),
        )
    };
    let remade = want != *shown;
    if remade {
        let blocks = (BASE + area::LIST) as *mut [u32; 4];
        let a = addrs();
        match want {
            Some(f) => {
                // SAFETY: the list's room in the area (`Format::fits`).
                unsafe {
                    fb::build_active(
                        m,
                        f,
                        &a,
                        (BASE + area::BLACK) as u32,
                        (BASE + area::LINES) as u32,
                        blocks,
                    )
                };
                // every line's header and borders, in both buffers
                for k in 0..2 {
                    let buf = fb::buffer((BASE + area::LINES) as u32, k) as usize;
                    for j in 0..fb::BLOCK_LINES {
                        let at = buf + 4 * j * fb::LINE_WORDS;
                        wr_words(at, head);
                        wr_words(at + 4 * (fb::PIXELS_AT + fb::PIXEL_WORDS), tail);
                    }
                }
            }
            // SAFETY: as above (`fits`, before the mode ran).
            None => unsafe { list::build_active(m, &a, p::RXF1, blocks) },
        }
        *shown = want;
    }
    if let Some(f) = want {
        // the framebuffer to show and the pointer, for all of this frame
        let at = fb::show_at(f, rd(BASE + area::SHOW_AT_OFF));
        wr(BASE + area::SHOWN_AT_OFF, at as u32);
        // SAFETY: core 1's own statics.
        unsafe {
            *addr_of_mut!(SHOW_AT) = at;
            *addr_of_mut!(POINTER) = fb::Pointer::from_words(
                rd(BASE + area::POINTER_AT_OFF),
                rd(BASE + area::POINTER_OFF),
                rd(BASE + area::POINTER_COLOURS_OFF),
            );
        }
        // the table from the palette, when it or the format changed (a
        // change shows from the next frame; the text path's ring, over the
        // table, runs in between formats). 256 colours are made every
        // frame: a word a colour, cheaper than comparing them.
        let mut changed = remade || f.depth == 8;
        // SAFETY: core 1's own static; 8 words, read and written by pointer
        // (no bounds checks: nothing here may call into flash).
        unsafe {
            let last = addr_of_mut!(LUT_PALETTE) as *mut u32;
            for i in 0..8 {
                let v = rd(BASE + area::PALETTE_OFF + 4 * i);
                if *last.add(i) != v {
                    *last.add(i) = v;
                    changed = true;
                }
            }
        }
        if changed {
            let pal = BASE + f.palette();
            // SAFETY: the table's room in the area (LUT_WORDS, for every format).
            unsafe {
                fb::lut(
                    f,
                    |i| rd(pal + 4 * (i >> 1)) >> (16 * (i & 1)),
                    (BASE + area::LUT) as *mut u32,
                )
            };
        }
    }
}

/// The handler's work for a framebuffer: a block of the picture into its
/// buffer, the one the DMA isn't sending.
#[inline(always)]
fn fb_nmi(m: &'static Mode, f: Format, target: usize) {
    let part = fb::picture_part(m, f, target);
    let Some(k) = part else {
        copy_step(m, f, target, None);
        return;
    };
    let buf = fb::buffer((BASE + area::LINES) as u32, k) as usize;
    // SAFETY: core 1's own statics, set by `frame_start`.
    let (at, ptr) = unsafe { (*addr_of!(SHOW_AT), *addr_of!(POINTER)) };
    for j in 0..fb::BLOCK_LINES {
        let out = (buf + 4 * (j * fb::LINE_WORDS + fb::PIXELS_AT)) as *mut u32;
        let y = k * fb::BLOCK_LINES + j;
        // SAFETY: the framebuffer (`show_at` keeps it in the area), the
        // table and the buffers are the area's (`area`); the row is in the
        // picture (`picture_part`).
        unsafe {
            fb::line(
                f,
                (BASE + area::FB + at) as *const u8,
                y,
                (BASE + area::LUT) as *const u32,
                out,
            );
            fb::pointer_over(f, ptr, (BASE + area::POINTER) as *const u32, y, out);
        }
    }
    copy_step(m, f, target, Some(k));
}

/// A copy Linux armed into the framebuffer shown (`area::COPY_OFF`): its
/// DMA channel waits on the XIP stream, which core 1 feeds a row count at
/// a time, never past the rows it has read of the frame that shows the
/// old picture (`COPY_READING`), then the rest once that frame's picture
/// is all read (`COPY_REST`). So that frame is all old and the next all
/// new: the copy has from when core 1 reads a row until it reads it again,
/// a frame later, to write it.
struct Copy {
    state: u32,
    /// The rows given the stream so far, up to `end`.
    next: u32,
    end: u32,
}

const COPY_IDLE: u32 = 0;
/// Armed outside a picture, or late in one: the next picture shows the
/// old one.
const COPY_WAITING: u32 = 1;
/// In the picture that shows the old one: rows up to those read.
const COPY_READING: u32 = 2;
/// That picture read: the rest.
const COPY_REST: u32 = 3;
/// Armed late in a picture: waiting for its end, then `COPY_WAITING`.
const COPY_LATE: u32 = 4;

static mut COPY: Copy = Copy {
    state: COPY_IDLE,
    next: 0,
    end: 0,
};

/// After the handler's part of block `target` (`k`: of the picture). In
/// RAM, as the handler is, once for both its callers.
#[unsafe(link_section = ".data.ram_func.glass_copy")]
#[inline(never)]
fn copy_step(m: &'static Mode, f: Format, target: usize, k: Option<usize>) {
    // SAFETY: core 1's own static; the handler doesn't nest (an NMI).
    let c = unsafe { &mut *addr_of_mut!(COPY) };
    if c.state == COPY_IDLE {
        let w = rd(BASE + area::COPY_OFF);
        if w == 0 {
            return;
        }
        c.next = w & 0xffff;
        c.end = w >> 16;
        // rows core 1 has read are given the stream at once, and must be
        // written before it reads them again: with it more than half a
        // picture past the copy's first row, that is too soon, so the
        // next frame (rows it has yet to read it follows down)
        let rows = (fb::picture_blocks(f) * fb::BLOCK_LINES) >> f.small as usize;
        c.state = match k {
            Some(k)
                if (((k + 1) * fb::BLOCK_LINES) >> f.small as usize) as u32
                    <= c.next + (rows / 2) as u32 =>
            {
                COPY_READING
            }
            Some(_) => COPY_LATE,
            None => COPY_WAITING,
        };
    }
    if c.state == COPY_LATE && k.is_none() {
        c.state = COPY_WAITING;
    }
    if c.state == COPY_WAITING && k.is_some() {
        c.state = COPY_READING;
    }
    if c.state == COPY_READING
        && k.is_none()
        && target >= fb::first_picture(m, f) + fb::picture_blocks(f)
    {
        c.state = COPY_REST;
    }
    // the framebuffer's rows read of this picture (a block is 4 lines,
    // 2 rows when 320x200 is doubled)
    let read = match k {
        Some(k) => (((k + 1) * fb::BLOCK_LINES) >> f.small as usize) as u32,
        None => 0,
    };
    let limit = match c.state {
        COPY_READING => read.min(c.end),
        COPY_REST => c.end,
        _ => c.next,
    };
    // what core 1 has read, for a check from Linux, before the stream may
    // write past it
    // SAFETY: core 1's own static (the handler counts it).
    let frame = unsafe { *addr_of!(FRAMES) } & 0xff;
    wr(
        BASE + area::COPY_STATUS_OFF,
        c.state | frame << 8 | read << 16,
    );
    if limit > c.next && rd(XIP_STREAM_CTR) == 0 && !crate::io::park_requested() {
        wr(XIP_STREAM_CTR, (limit - c.next) * (f.stride() / 4) as u32);
        c.next = limit;
    }
    // all given the stream: rows core 1 has read of the frame on its way
    // (so this one shows them old, the next new), or the rest after it
    if (c.state == COPY_READING || c.state == COPY_REST) && c.next == c.end {
        c.state = COPY_IDLE;
        wr(BASE + area::COPY_OFF, 0);
    }
}

/// Stop the display: no more handler, the two channels aborted, the HSTX
/// reset and its clock and pins off (nothing toggling near the radio). The
/// other channels (the radio's, the SD card's) go on. Core 1.
fn stop() {
    // Already off: nothing to stop, and the HSTX's reset can't finish
    // without its clock.
    // SAFETY: core 1's own static; the handler checks it first.
    if !unsafe { *addr_of!(RUNNING) } {
        return;
    }
    // SAFETY: as above.
    unsafe { *addr_of_mut!(RUNNING) = false };
    wr(DMA_INTE0, rd(DMA_INTE0) & !(1 << list::CH_DATA));
    // the write done (read back), so a handler it raised has run
    let _ = rd(DMA_INTE0);
    cortex_m::asm::dsb();
    cortex_m::asm::isb();
    // RP2350-E5: both channels of a chain disabled before the abort
    wr(ch(list::CH_CTRL, AL1_CTRL), list::chain_to(list::CH_CTRL));
    wr(ch(list::CH_DATA, AL1_CTRL), list::chain_to(list::CH_DATA));
    let both = 1 << list::CH_CTRL | 1 << list::CH_DATA;
    wr(DMA_CHAN_ABORT, both);
    while rd(DMA_CHAN_ABORT) & both != 0 {}
    y_stop();
    wr(p::CTRL + p::CLR, p::SM1_EN);
    wr(DMA_INTS0, 1 << list::CH_DATA);
    wr(RESETS + SET, RESET_HSTX);
    wr(RESETS + CLR, RESET_HSTX);
    while rd(RESET_DONE) & RESET_HSTX == 0 {}
    for p in hstx::FIRST_PIN..hstx::FIRST_PIN + hstx::PINS {
        pins::set_function(p, pins::FUNC_NULL);
    }
    wr(CLK_HSTX_CTRL, 0);
    wr(BASE + area::SIZE_OFF, 0);
    wr(BASE + area::MODE_OFF, 0);
}

/// Core 1's loop, when the display started: a mode change Linux asks for
/// (`glass::area`), done between two blocks.
#[inline(always)]
pub fn poll() {
    if RESTART.swap(false, Ordering::Relaxed) {
        restart();
    }
    let req = rd(BASE + area::REQUEST_OFF);
    if req >> 16 != rd(BASE + area::ACK_OFF) >> 16 {
        change(req);
    }
}

/// The display started again in its mode, after a frame out of step.
#[inline(never)]
fn restart() {
    let display = rd(BASE + area::MODE_OFF) as u8;
    if let Some(m) = glass::mode::by_config(display) {
        stop();
        run(m, display, true);
    }
}

#[inline(never)]
fn change(req: u32) {
    let n = req as u8;
    // SAFETY: written once, before core 1 ran.
    let sys_hz = unsafe { *addr_of!(SYS_HZ) };
    let result = match glass::mode::by_config(n) {
        _ if n == 0 => {
            stop();
            area::ACK_DONE
        }
        None => area::ACK_NO_MODE,
        Some(m) if !fits(m, sys_hz) => area::ACK_CANT,
        Some(m) => {
            stop();
            run(m, n, true);
            area::ACK_DONE
        }
    };
    fence(Ordering::SeqCst);
    wr(BASE + area::ACK_OFF, req & 0xffff_0000 | result);
}

// ---- core 1 ---------------------------------------------------------------------

/// Core 1: its vector table into the area (SRAM) with `nmi` as its NMI, and
/// DMA_IRQ_0 made its NMI. Only after `start` said yes.
pub fn core1_start() {
    let vt = BASE + area::VTOR;
    let from = rd(VTOR) as usize;
    for i in 0..area::VTOR_WORDS {
        wr(vt + 4 * i, rd(from + 4 * i));
    }
    wr(vt + 4 * 2, nmi as *const () as usize as u32 | 1);
    fence(Ordering::SeqCst);
    cortex_m::asm::dsb();
    wr(VTOR, vt as u32);
    cortex_m::asm::dsb();
    cortex_m::asm::isb();
    // not through the NVIC: only the NMI takes it
    wr(EPPB_NMI_MASK0, rd(EPPB_NMI_MASK0) | 1 << IRQ_DMA_0);
    // the frames need the NMI from their first block
    // SAFETY: set by `start` on core 0 before core 1 ran.
    if unsafe { *addr_of!(RUNNING) } {
        go_frames();
    }
}

/// DMA_IRQ_0 on core 1: a block of the frame is done; write the stream of
/// the active part due two blocks on (`glass::list`). SRAM only, nothing inlined from flash
/// (its callees are `#[inline(always)]`, memset and memcpy are in SRAM with
/// the feature "core1-sram").
#[unsafe(link_section = ".data.ram_func.glass_nmi")]
#[inline(never)]
extern "C" fn nmi() {
    wr(DMA_INTS0, 1 << list::CH_DATA);
    // SAFETY: core 1's own static, which `stop` clears before the DMA does.
    if !unsafe { *addr_of!(RUNNING) } {
        return;
    }
    // SAFETY: core 1's own statics; the handler doesn't nest (an NMI).
    let (m, frames, last) = unsafe {
        (
            &*addr_of!(MODE),
            &mut *addr_of_mut!(FRAMES),
            &mut *addr_of_mut!(LAST_TARGET),
        )
    };
    // The control channel has loaded the next block once it is idle again
    // with its read address past the last target: until it has started
    // (a few cycles after the block that raised this ended), the address
    // still says the last target, which is being sent.
    let list_addr = (BASE + area::LIST) as u32;
    let mut reads = 0;
    let target = loop {
        let busy = rd(ch(list::CH_CTRL, CTRL_TRIG)) & list::BUSY != 0;
        let t = list::target(rd(ch(list::CH_CTRL, READ_ADDR)), list_addr);
        if !busy && (t != *last || reads > STALE_READS) {
            break t;
        }
        reads += 1;
    };
    // SAFETY: as above.
    let dbg = unsafe { &mut *addr_of_mut!(DBG) };
    if reads > STALE_READS {
        dbg[2] += 1;
        dbg_put(dbg, 2);
    }
    if target == *last {
        return;
    }
    *last = target;
    if target == list::FIRST_ACTIVE {
        *frames = frames.wrapping_add(1);
        wr(BASE + area::FRAMES_OFF, *frames);
    }
    if target == list::FIRST_ACTIVE - 1 {
        pio_nmi(m, target, dbg, list_addr);
        frame_start(m);
        // a copy Linux gave up on (its word cleared): dropped
        if rd(BASE + area::COPY_OFF) == 0 {
            // SAFETY: core 1's own static, as in `copy_step`.
            unsafe { (*addr_of_mut!(COPY)).state = COPY_IDLE };
        }
        return;
    }
    // SAFETY: core 1's own static; `frame_start` sets it.
    match unsafe { *addr_of!(SHOWN) } {
        Some(f) => fb_nmi(m, f, target),
        None => pio_nmi(m, target, dbg, list_addr),
    }
}
