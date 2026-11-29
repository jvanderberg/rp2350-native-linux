//! The HDMI glass terminal's hardware: the HSTX on GP12-19 sending DVI
//! (TMDS) from scanlines core 1 draws out of Linux's text grid.
//!
//! - **Core 0** (`start`, before core 1 and Linux): clk_hstx from clk_sys
//!   (the mode's divider), the HSTX's lanes and encoder, the pins, the
//!   display area (`glass::area`) with its blanking lines, ring headers and
//!   DMA list, and the two DMA channels (`glass::list`), which from then on
//!   feed the HSTX whole frames with no CPU.
//! - **Core 1** (`core1_start`, then `nmi`): the data channel's blocks
//!   raise DMA_IRQ_0, which on core 1 is its NMI (EPPB NMI_MASK0), so it
//!   runs whatever core 1 is doing: in `wfi` with PRIMASK set (its loop's
//!   way of sleeping), parked while Linux writes flash, or in the radio's
//!   driver. Each draws the next eight lines into the half of the ring the
//!   DMA has just left. The handler, the renderer inlined into it, its
//!   vector table and its data are all in SRAM: nothing in it reads flash.
//!
//! The mode must match clk_sys (`glass::mode`: setup sets the CPU speed from
//! it); after failed boots the stub runs at the stock speed and the display
//! stays off. Linux changes the mode, or turns the display off and on
//! again (`poll`): all the modes have the same CPU speed.

use core::ptr::{addr_of, addr_of_mut};
use core::sync::atomic::{Ordering, fence};

use crate::io::{rd, wr};
use crate::pins;
use glass::mode::Mode;
use glass::render::{LINES_PER_BLOCK, Screen};
use glass::{area, hstx, list};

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
/// The block the last NMI drew for (`usize::MAX`: none yet).
static mut LAST_TARGET: usize = usize::MAX;
/// How many times the NMI reads the control channel waiting for it to
/// move on from the last target (it takes a few cycles to start).
const STALE_READS: u32 = 256;

// Debug counters, in spare shared words at 0xd0 (DEBUG, not for merge):
// 0 late blocks, 1 longest draw (µs), 2 blocks cut short (BUDGET_US) or
// whose wait hit STALE_READS,
// 3 blocks drawn, 4 total µs drawing, 5..7 draws < 128 µs, < 254 µs, more.
const DBG_OFF: usize = 0xd0;
const TIMERAWL: usize = 0x400b_0028;
static mut DBG: [u32; 10] = [0; 10];
#[inline(always)]
fn dbg_put(d: &[u32; 10], i: usize) {
    wr(BASE + DBG_OFF + 4 * i, d[i]);
}

/// Where the DMA list and its parts are.
fn addrs() -> list::Addrs {
    list::Addrs {
        list: (BASE + area::LIST) as u32,
        blank: (BASE + area::BLANK) as u32,
        wrap: (BASE + area::WRAP) as u32,
        ring: (BASE + area::RING) as u32,
        hstx_fifo: HSTX_FIFO_WRITE,
        ctrl_read_addr: ch(list::CH_CTRL, READ_ADDR) as u32,
    }
}

fn wr_words(at: usize, words: &[u32]) {
    for (i, &w) in words.iter().enumerate() {
        wr(at + 4 * i, w);
    }
}

/// Whether mode `m` can run: clk_sys is its speed and the area has room.
fn fits(m: &Mode, sys_hz: u32) -> bool {
    sys_hz == m.cpu_khz * 1000
        && list::blocks(m) <= area::LIST_MAX_BLOCKS
        && area::RING + area::ring_bytes(m.width()) <= area::SIZE as usize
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
        wr(BASE + area::MODES_OFF + 4 + 8 * i, md.width() as u32 | (md.height() as u32) << 16);
        wr(BASE + area::MODES_OFF + 8 + 8 * i, md.refresh_mhz());
    }
    // the DMA first on the bus: a late word is a broken line
    wr(BUSCTRL_PRIORITY, rd(BUSCTRL_PRIORITY) | PRIORITY_DMA_R | PRIORITY_DMA_W);
    run(m, display);

    // the header Linux reads; the magic last
    wr(BASE + area::VERSION_OFF, area::VERSION);
    fence(Ordering::SeqCst);
    wr(BASE + area::MAGIC_OFF, area::MAGIC);
    true
}

/// Run mode `m` (it `fits`), from a stopped display: clk_hstx, the
/// blanking lines, the ring (its first two parts drawn), the DMA list, the
/// HSTX and its pins, then the DMA. Core 0 from `start`, or core 1 from
/// `poll` (the handler is off then: `RUNNING`).
fn run(m: &'static Mode, display: u8) {
    let (w, h) = (m.width(), m.height());
    let block_us = (LINES_PER_BLOCK as u64 * u64::from(m.h.total()) * 1_000_000 / u64::from(m.pixel_hz())) as u32;
    // SAFETY: the handler doesn't run (core 1 before `core1_start`, or
    // `RUNNING` false), so these are ours.
    let pins = unsafe {
        *addr_of_mut!(MODE) = *m;
        *addr_of_mut!(BUDGET_US) = block_us * 7 / 8;
        *addr_of_mut!(LAST_TARGET) = usize::MAX;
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
        wr_words(BASE + area::BLANK + 4 * hstx::BLANK_WORDS * (area::BLANK_OFF_LINES + i), &on_line);
    }
    let header = hstx::active_header(m);
    let a = addrs();
    // SAFETY: the area's shared part (SRAM), read only here.
    let shared = unsafe { core::slice::from_raw_parts(BASE as *const u32, area::SHARED as usize / 4) };
    let screen = Screen::from_shared(shared, w, h);
    for k in 0..2 {
        for i in 0..LINES_PER_BLOCK {
            let slot = BASE + area::RING + list::slot_offset(m, k, i);
            wr_words(slot, &header);
            // the first two parts drawn now, so the first frame is whole
            // before the handler runs
            // SAFETY: this slot's pixels, in the ring, which no DMA reads yet.
            let px = unsafe { core::slice::from_raw_parts_mut((slot + 4 * hstx::HEADER_WORDS) as *mut u32, w / 4) };
            screen.line(w, h, k * LINES_PER_BLOCK + i, px);
        }
    }
    // SAFETY: the list's room in the area (`fits`).
    let blocks = unsafe { core::slice::from_raw_parts_mut((BASE + area::LIST) as *mut [u32; 4], list::blocks(m)) };
    list::build(m, &a, blocks);
    wr(BASE + area::WRAP, a.list);
    wr(BASE + area::SIZE_OFF, w as u32 | (h as u32) << 16);
    wr(BASE + area::MODE_OFF, u32::from(display));

    // the HSTX: lanes on the pins, the RGB332 encoder, then on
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
    wr(ch(list::CH_CTRL, WRITE_ADDR), ch(list::CH_DATA, AL1_CTRL) as u32);
    wr(ch(list::CH_CTRL, TRANS_COUNT), 4);
    wr(DMA_INTS0, 1 << list::CH_DATA);
    // SAFETY: as above; the handler may run from here.
    unsafe { *addr_of_mut!(RUNNING) = true };
    fence(Ordering::SeqCst);
    wr(DMA_INTE0, rd(DMA_INTE0) | 1 << list::CH_DATA);
    wr(ch(list::CH_CTRL, CTRL_TRIG), list::CTRL_CHANNEL);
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
    let req = rd(BASE + area::REQUEST_OFF);
    if req >> 16 != rd(BASE + area::ACK_OFF) >> 16 {
        change(req);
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
            run(m, n);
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
}

/// DMA_IRQ_0 on core 1: a block of the frame is done; draw the active part
/// due two blocks on (`glass::list`). SRAM only, nothing inlined from flash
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
    let (m, frames, last) = unsafe { (&*addr_of!(MODE), &mut *addr_of_mut!(FRAMES), &mut *addr_of_mut!(LAST_TARGET)) };
    // The control channel has loaded the next block once it is idle again
    // with its read address past the last target: until it has started
    // (a few cycles after the block that raised this ended), the address
    // still says the last target, whose half of the ring is being sent.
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
    let Some(k) = list::active_part(m, target) else { return };
    let (w, h) = (m.width(), m.height());
    // SAFETY: the area (SRAM): the part Linux writes, read only here.
    let shared = unsafe { core::slice::from_raw_parts(BASE as *const u32, area::SHARED as usize / 4) };
    let screen = Screen::from_shared(shared, w, h);
    let t0 = rd(TIMERAWL);
    // SAFETY: written once, before the display started.
    let budget = unsafe { *addr_of!(BUDGET_US) };
    let mut over = false;
    for i in 0..LINES_PER_BLOCK {
        let px = BASE + area::RING + list::slot_offset(m, k, i) + 4 * hstx::HEADER_WORDS;
        // SAFETY: a slot of the half of the ring the DMA has left.
        let out = unsafe { core::slice::from_raw_parts_mut(px as *mut u32, w / 4) };
        over = over || rd(TIMERAWL).wrapping_sub(t0) > budget;
        if over {
            out.fill(0);
        } else {
            screen.line(w, h, k * LINES_PER_BLOCK + i, out);
        }
    }
    if over {
        dbg[2] += 1;
        dbg_put(dbg, 2);
    }
    let us = rd(TIMERAWL).wrapping_sub(t0);
    dbg[1] = dbg[1].max(us);
    dbg[3] += 1;
    dbg[4] = dbg[4].wrapping_add(us);
    dbg[if us < 128 { 5 } else if us < 254 { 6 } else { 7 }] += 1;
    for i in [1, 3, 4, 5, 6, 7] {
        dbg_put(dbg, i);
    }
    // late: the control channel has moved on, so the half just drawn is
    // already being sent
    if list::target(rd(ch(list::CH_CTRL, READ_ADDR)), list_addr) != target {
        dbg[0] += 1;
        dbg_put(dbg, 0);
    }
}
