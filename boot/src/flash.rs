//! Flash erase and program for Linux (the /home MTD driver,
//! linux/drivers/rp2350/rp2350-flash.c).
//!
//! Linux on core 0 runs in place from this flash, and its RAM is the PSRAM
//! on the same QMI. While the flash erases or programs, no XIP access may
//! happen on either chip select. So Linux calls `nb_flash_entry` (its
//! address is in the I/O area at `FL_ENTRY`), which lives in SRAM with
//! everything it calls, and:
//! - masks interrupts and moves to an SRAM stack (`FL_STACK_TOP`): the
//!   caller's stack is in PSRAM;
//! - refuses anything outside `REGIONS` (constants here, not in shared
//!   memory): the /home region, 0x10100000-0x101FFFFF, and a 64 KiB scratch
//!   region at 0x10FF0000 for tests. Never the stub, the kernel, the board
//!   config sector or the root filesystem. `FL_START`/`FL_END` show the /home one;
//! - parks core 1 in an SRAM loop (`io::serve_park`, rung awake with
//!   `BELL1_PARK`), giving up after a second;
//! - saves the QMI window settings (the board's flash timing, the PSRAM's
//!   QPI setup on CS1), the QSPI pads and XIP_CTRL, calls the bootrom's
//!   `connect_internal_flash`, `flash_exit_xip` and erase or program, and
//!   restores them all;
//! - invalidates only the XIP cache lines of the range it changed: the rest
//!   of the cache, with Linux's dirty PSRAM lines, stays as it was.
//!
//! One call erases one 4 KB sector (about 45 ms, 400 ms at most) or
//! programs one 256-byte page from `FL_PAGE_BUF` (under a millisecond);
//! Linux is frozen meanwhile. An erase of a sector that is already blank
//! is skipped.
//!
//! `nb_flash_entry(op, addr, 0)`: op 1 erases the sector at `addr`, op 2
//! programs the page at `addr` (XIP addresses). Returns 0, -EINVAL (-22)
//! for a bad range, or -EBUSY (-16) if core 1 did not park or the XIP
//! stream or a DMA channel was still using flash or PSRAM (`xip_in_use`:
//! the bootrom's functions would never return).
//!
//! The stub writes the board config sector (`config`) through the same
//! routine, with `write_config`, from core 0 before core 1 starts: only
//! then is that sector open (`CONFIG_OPEN`), and with no core 1 there is
//! nothing to park. Setup also reads what /home holds (`home`) and can make
//! it an empty jffs2 (`format_home`), from core 0 in the same way.

use core::ptr::{read_volatile, write_volatile};
use core::sync::atomic::{AtomicBool, Ordering};

use crate::io::{
    self, FL_END, FL_PAGE_BUF, FL_STACK_LIMIT, FL_STACK_TOP, FL_START, PARK_ACK, PARK_REQ,
};
use rp235x_hal::rom_data;

pub const REGION_START: u32 = 0x1010_0000;
pub const REGION_END: u32 = 0x1020_0000;
/// The scratch region (the last 64 KiB below 0x11000000), for testing
/// writes without touching /home.
pub const SCRATCH_START: u32 = 0x10ff_0000;
pub const SCRATCH_END: u32 = 0x1100_0000;
const SECTOR: u32 = 4096;
/// The board config sector, writable only by the stub (`write_config`).
const CONFIG_SECTOR: u32 = crate::config::ADDR;
/// Set while core 0 writes the config, before core 1 runs.
static CONFIG_OPEN: AtomicBool = AtomicBool::new(false);
/// Set once core 1 runs its loop (and can be parked).
pub static CORE1_UP: AtomicBool = AtomicBool::new(false);
const PAGE: u32 = 256;
const XIP_BASE: u32 = 0x1000_0000;
const XIP_NOCACHE_NOALLOC: u32 = 0x1400_0000;

const OP_ERASE: u32 = 1;
const OP_PROGRAM: u32 = 2;

const QMI: u32 = 0x400d_0000;
const QMI_DIRECT_CSR: u32 = QMI;
const QMI_M0: u32 = QMI + 0x0c;
const QMI_M0_RFMT: u32 = QMI + 0x10;
const QMI_WINDOW_REGS: u32 = 10;
const RFMT_PREFIX_LEN: u32 = 1 << 12;
const DIRECT_EN: u32 = 1 << 0;
const DIRECT_BUSY: u32 = 1 << 1;
const DIRECT_ASSERT_CS0N: u32 = 1 << 2;
const DIRECT_ASSERT_CS1N: u32 = 1 << 3;
const XIP_CTRL: u32 = 0x400c_8000;
const PADS_QSPI_IO: u32 = 0x4004_0004;
const PADS_QSPI_N: u32 = 6;
const XIP_MAINTENANCE: u32 = 0x1800_0000;
const XIP_INVALIDATE_BY_ADDRESS: u32 = 2;
const XIP_LINE: u32 = 8;
const REG_CLR: u32 = 0x3000;
const BLOCK64: u32 = 1 << 16;
const CMD_BLOCK_ERASE: u8 = 0xd8;
const TIMERAWL: u32 = 0x400b_0028;
const PARK_TIMEOUT_US: u32 = 1_000_000;

#[inline(always)]
fn rd(a: u32) -> u32 {
    // SAFETY: a fixed RP2350 register or SRAM address.
    unsafe { read_volatile(a as *const u32) }
}
#[inline(always)]
fn wr(a: u32, v: u32) {
    // SAFETY: as rd.
    unsafe { write_volatile(a as *mut u32, v) }
}

/// Bootrom entry points, looked up at boot (the lookup runs from flash).
#[repr(C)]
struct Rom {
    connect: unsafe extern "C" fn(),
    exit_xip: unsafe extern "C" fn(),
    erase: unsafe extern "C" fn(u32, usize, u32, u8),
    program: unsafe extern "C" fn(u32, *const u8, usize),
}

static mut ROM: Option<Rom> = None;

unsafe extern "C" {
    fn nb_flash_entry(op: u32, addr: u32, len: u32) -> i32;
}

/// Core 0 at boot: look the bootrom functions up and publish the routine.
pub fn init() {
    // SAFETY: core 0 at boot, before core 1 and Linux run.
    unsafe {
        *core::ptr::addr_of_mut!(ROM) = Some(Rom {
            connect: rom_data::connect_internal_flash::ptr(),
            exit_xip: rom_data::flash_exit_xip::ptr(),
            erase: rom_data::flash_range_erase::ptr(),
            program: rom_data::flash_range_program::ptr(),
        });
    }
    io::wr(FL_START, REGION_START);
    io::wr(FL_END, REGION_END);
    io::wr(io::FL_ENTRY, nb_flash_entry as *const () as u32 | 1);
}

// Linux calls this: interrupts off, onto the SRAM stack, the body, back.
// The SRAM stack is below the stub's own (main.rs's MSPLIM, the stack
// limit): no limit while on it, the caller's back after (Linux has none).
core::arch::global_asm!(
    ".section .data.ram_func.flash_entry,\"ax\",%progbits",
    ".balign 4",
    ".global nb_flash_entry",
    ".type nb_flash_entry,%function",
    ".thumb_func",
    "nb_flash_entry:",
    "push {{r4, r5, r6, r7, lr}}",
    "mrs r5, primask",
    "cpsid i",
    "mrs r7, msplim",
    "movs r6, #0",
    "msr msplim, r6",
    "mov r4, sp",
    "ldr r6, ={top}",
    "mov sp, r6",
    "ldr r6, ={limit}",
    "msr msplim, r6",
    "bl nb_flash_body",
    "movs r6, #0",
    "msr msplim, r6",
    "mov sp, r4",
    "msr msplim, r7",
    "msr primask, r5",
    "pop {{r4, r5, r6, r7, pc}}",
    ".ltorg",
    ".size nb_flash_entry, . - nb_flash_entry",
    top = const FL_STACK_TOP,
    limit = const FL_STACK_LIMIT,
);

const XIP_STREAM_CTR: u32 = 0x400c_8018;
const DMA: u32 = 0x5000_0000;
const DMA_CHANNELS: u32 = 16;
const DMA_CH_READ_ADDR: u32 = 0x00;
const DMA_CH_WRITE_ADDR: u32 = 0x04;
const DMA_CH_CTRL_TRIG: u32 = 0x0c;
const DMA_BUSY: u32 = 1 << 26;
const DMA_EN: u32 = 1;
const RESETS_RESET_DONE: u32 = 0x4002_0008;
const RESET_DMA: u32 = 1 << 2;
/// Flash and PSRAM, every alias: 0x10000000-0x1fffffff.
#[inline(always)]
const fn in_xip(a: u32) -> bool {
    a >> 28 == 1
}

/// Whether anything but the CPUs still reads or writes flash or PSRAM: the
/// XIP stream running, or a DMA channel busy with an address there (and
/// enabled: one paused, EN cleared, keeps BUSY but starts nothing more). The
/// bootrom's flash functions never return if the QMI is fetched from in
/// direct mode, which hangs the whole chip (Linux's RAM is that PSRAM), so
/// a caller that left one running gets -EBUSY instead. Linux stops its
/// own first: the PIO DMA (rp2350-pio.c), the display's copies
/// (rp2350-glass.c).
///
/// A DMA still in reset (setup, before core 1 and Linux) runs nothing, and
/// isn't read: a read of a block in reset never completes, and would hang
/// core 0 here (setup's save did, until the watchdog reset the board).
#[inline(always)]
fn xip_in_use() -> bool {
    if rd(XIP_STREAM_CTR) != 0 {
        return true;
    }
    if rd(RESETS_RESET_DONE) & RESET_DMA == 0 {
        return false;
    }
    let mut ch = 0;
    while ch < DMA_CHANNELS {
        let base = DMA + 0x40 * ch;
        if rd(base + DMA_CH_CTRL_TRIG) & (DMA_BUSY | DMA_EN) == DMA_BUSY | DMA_EN
            && (in_xip(rd(base + DMA_CH_READ_ADDR)) || in_xip(rd(base + DMA_CH_WRITE_ADDR)))
        {
            return true;
        }
        ch += 1;
    }
    false
}

/// Whether `len` bytes at `addr` read as erased (uncached alias).
#[inline(always)]
fn blank(addr: u32, len: u32) -> bool {
    let mut a = addr - XIP_BASE + XIP_NOCACHE_NOALLOC;
    let end = a + len;
    while a < end {
        if rd(a) != u32::MAX {
            return false;
        }
        a += 4;
    }
    true
}

#[unsafe(no_mangle)]
#[inline(never)]
#[unsafe(link_section = ".data.ram_func.flash_body")]
extern "C" fn nb_flash_body(op: u32, addr: u32, _len: u32) -> i32 {
    let size = if op == OP_ERASE { SECTOR } else { PAGE };
    let inside = |start: u32, end: u32| addr >= start && addr < end && end - addr >= size;
    if (op != OP_ERASE && op != OP_PROGRAM)
        || !addr.is_multiple_of(size)
        || !(inside(REGION_START, REGION_END)
            || inside(SCRATCH_START, SCRATCH_END)
            || CONFIG_OPEN.load(Ordering::SeqCst) && inside(CONFIG_SECTOR, CONFIG_SECTOR + SECTOR))
    {
        return -22;
    }
    // SAFETY: set once at boot (`init`), read only.
    let rom = unsafe { &*core::ptr::addr_of!(ROM) };
    let Some(rom) = rom else { return -22 };
    if rd(QMI_M0_RFMT) & (3 * RFMT_PREFIX_LEN) == 0 {
        return -22;
    }
    if op == OP_ERASE && blank(addr, SECTOR) {
        return 0;
    }
    // core 1 into its SRAM loop (if it runs yet)
    let park = CORE1_UP.load(Ordering::SeqCst);
    let mut park_epoch = 0u32;
    if park {
        // Advance to the next odd epoch so a late PARK_ACK from a prior
        // timed-out attempt can never satisfy this handshake.
        park_epoch = (PARK_REQ.load(Ordering::Relaxed) & !1).wrapping_add(1);
        PARK_REQ.store(park_epoch, Ordering::SeqCst);
        wr(0xd000_0180, crate::io::BELL1_PARK); // SIO DOORBELL_OUT_SET
        let t0 = rd(TIMERAWL);
        while PARK_ACK.load(Ordering::SeqCst) != park_epoch {
            if rd(TIMERAWL).wrapping_sub(t0) > PARK_TIMEOUT_US {
                PARK_REQ.store(park_epoch.wrapping_add(1), Ordering::SeqCst);
                return -16;
            }
        }
    }
    // core 1 parked (its loop starts no transfer now): what still runs
    if xip_in_use() {
        if park {
            PARK_REQ.store(park_epoch.wrapping_add(1), Ordering::SeqCst);
            while PARK_ACK.load(Ordering::SeqCst) == park_epoch {
                core::hint::spin_loop();
            }
        }
        return -16;
    }
    let t1 = rd(TIMERAWL);
    let offs = addr - XIP_BASE;

    // uninitialised, so no memclr call (that one is in flash)
    let mut qmi = core::mem::MaybeUninit::<[u32; QMI_WINDOW_REGS as usize]>::uninit();
    let mut pads = core::mem::MaybeUninit::<[u32; PADS_QSPI_N as usize]>::uninit();
    let qp = qmi.as_mut_ptr().cast::<u32>();
    let pp = pads.as_mut_ptr().cast::<u32>();
    let mut i = 0;
    // SAFETY: i < the arrays' lengths throughout.
    unsafe {
        while i < QMI_WINDOW_REGS {
            qp.add(i as usize).write_volatile(rd(QMI_M0 + 4 * i));
            i += 1;
        }
        i = 0;
        while i < PADS_QSPI_N {
            pp.add(i as usize).write_volatile(rd(PADS_QSPI_IO + 4 * i));
            i += 1;
        }
    }
    let xip_ctrl = rd(XIP_CTRL);
    // SAFETY: bootrom code (not XIP); interrupts are masked, core 1 is
    // parked and the page is in SRAM.
    unsafe {
        (rom.connect)();
        (rom.exit_xip)();
        if op == OP_ERASE {
            (rom.erase)(offs, SECTOR as usize, BLOCK64, CMD_BLOCK_ERASE);
        } else {
            (rom.program)(offs, FL_PAGE_BUF as *const u8, PAGE as usize);
        }
    }
    // out of direct mode, then the saved windows, pads and XIP_CTRL
    wr(
        QMI_DIRECT_CSR + REG_CLR,
        DIRECT_EN | DIRECT_ASSERT_CS0N | DIRECT_ASSERT_CS1N,
    );
    while rd(QMI_DIRECT_CSR) & (DIRECT_EN | DIRECT_BUSY) != 0 {}
    // SAFETY: as above.
    unsafe {
        i = 0;
        while i < QMI_WINDOW_REGS {
            wr(QMI_M0 + 4 * i, qp.add(i as usize).read_volatile());
            i += 1;
        }
        i = 0;
        while i < PADS_QSPI_N {
            wr(PADS_QSPI_IO + 4 * i, pp.add(i as usize).read_volatile());
            i += 1;
        }
    }
    wr(XIP_CTRL, xip_ctrl);
    // drop stale cached copies of the changed range
    let mut a = offs;
    while a < offs + size {
        // SAFETY: XIP cache maintenance space; one write per line.
        unsafe {
            write_volatile(
                (XIP_MAINTENANCE + a + XIP_INVALIDATE_BY_ADDRESS) as *mut u8,
                0,
            )
        };
        a += XIP_LINE;
    }
    rd(QMI_M0 + 4 * (QMI_WINDOW_REGS - 1));
    rd(XIP_CTRL);
    cortex_m::asm::dsb();
    cortex_m::asm::isb();
    let dt = rd(TIMERAWL).wrapping_sub(t1);

    if park {
        PARK_REQ.store(park_epoch.wrapping_add(1), Ordering::SeqCst);
        while PARK_ACK.load(Ordering::SeqCst) == park_epoch {
            core::hint::spin_loop();
        }
    }

    use crate::io::{FL_ERASES, FL_PAGES, FL_STALL_MAX_US, FL_STALL_TOTAL_MS};
    let count = if op == OP_ERASE { FL_ERASES } else { FL_PAGES } as u32;
    wr(count, rd(count) + 1);
    if dt > rd(FL_STALL_MAX_US as u32) {
        wr(FL_STALL_MAX_US as u32, dt);
    }
    // total stall in ms; the microseconds left over in the spare word after it
    let rest = FL_STALL_TOTAL_MS as u32 + 4;
    let us = rd(rest) + dt;
    wr(
        FL_STALL_TOTAL_MS as u32,
        rd(FL_STALL_TOTAL_MS as u32) + us / 1000,
    );
    wr(rest, us % 1000);
    0
}

/// Core 0, before core 1 starts: erase the config sector and program it
/// with `image`, page by page through the I/O area's page buffer. Returns
/// the routine's error, if any.
/// Erases the config sector and writes `image` at its start; the rest of
/// the sector stays erased.
pub fn write_config(image: &[u8; crate::config::LEN]) -> Result<(), i32> {
    if CORE1_UP.load(Ordering::SeqCst) {
        return Err(-16);
    }
    CONFIG_OPEN.store(true, Ordering::SeqCst);
    let r = (|| {
        // SAFETY: the routine, with interrupts masked inside; a sector address.
        let e = unsafe { nb_flash_entry(OP_ERASE, CONFIG_SECTOR, 0) };
        if e != 0 {
            return Err(e);
        }
        for (i, page) in image.chunks(PAGE as usize).enumerate() {
            if page.iter().all(|&b| b == 0xff) {
                continue;
            }
            for (j, &b) in page.iter().enumerate() {
                // SAFETY: the I/O area's page buffer, 256 bytes.
                unsafe { write_volatile((FL_PAGE_BUF + j) as *mut u8, b) };
            }
            // SAFETY: as above; a page address.
            let e = unsafe { nb_flash_entry(OP_PROGRAM, CONFIG_SECTOR + i as u32 * PAGE, 0) };
            if e != 0 {
                return Err(e);
            }
        }
        Ok(())
    })();
    CONFIG_OPEN.store(false, Ordering::SeqCst);
    r
}

/// /home's jffs2 erase block: rp2350-flash.c's (four sectors). Linux's
/// overlay-init mounts /home only if one of them starts with a node.
const HOME_BLOCK: u32 = 16 * 1024;
/// The node at the start of each erase block of an empty jffs2, as
/// `flash_eraseall -j` writes it: a cleanmarker. Magic 0x1985, node type
/// 0x2003, length 12, then the CRC-32 of those 8 bytes (jffs2's, seed 0 and
/// no final inversion), all little-endian.
const CLEANMARKER: [u8; 12] = [
    0x85, 0x19, 0x03, 0x20, 0x0c, 0x00, 0x00, 0x00, 0xb1, 0xb0, 0x1e, 0xe4,
];
const JFFS2_MAGIC: u32 = 0x1985;

/// What the /home flash region holds.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Home {
    /// jffs2 (an erase block starts with a node): Linux mounts it, and
    /// /home and /root are kept across reboots.
    Jffs2,
    /// Erased throughout: /home is in RAM until it is initialized.
    Erased,
    /// Something else (another firmware's files or code): /home is in RAM,
    /// and Linux leaves the flash as it is.
    Other,
}

/// What /home holds, read through the uncached alias: the same test as
/// overlay-init's (a node's magic at an erase block's start), then
/// whether the whole region is erased.
pub fn home() -> Home {
    let mut a = REGION_START;
    while a < REGION_END {
        if rd(a - XIP_BASE + XIP_NOCACHE_NOALLOC) & 0xffff == JFFS2_MAGIC {
            return Home::Jffs2;
        }
        a += HOME_BLOCK;
    }
    if blank(REGION_START, REGION_END - REGION_START) {
        Home::Erased
    } else {
        Home::Other
    }
}

/// Core 0, before core 1 starts (setup): erase /home and write a
/// cleanmarker at the start of each erase block, an empty jffs2, as
/// `flash_eraseall -j` makes it. `progress(done, of)` runs after each
/// sector (to poll the console and feed the watchdog: a full erase takes
/// about 12 s; sectors already erased are skipped). Returns the routine's
/// error, or -EIO (-5) if the flash doesn't read back as written.
pub fn format_home(mut progress: impl FnMut(u32, u32)) -> Result<(), i32> {
    if CORE1_UP.load(Ordering::SeqCst) {
        return Err(-16);
    }
    let sectors = (REGION_END - REGION_START) / SECTOR;
    for i in 0..sectors {
        // SAFETY: the routine, with interrupts masked inside; a sector address.
        let e = unsafe { nb_flash_entry(OP_ERASE, REGION_START + i * SECTOR, 0) };
        if e != 0 {
            return Err(e);
        }
        progress(i + 1, sectors);
    }
    for j in 0..PAGE as usize {
        let b = CLEANMARKER.get(j).copied().unwrap_or(0xff);
        // SAFETY: the I/O area's page buffer, 256 bytes.
        unsafe { write_volatile((FL_PAGE_BUF + j) as *mut u8, b) };
    }
    let mut a = REGION_START;
    while a < REGION_END {
        // SAFETY: as above; a page address.
        let e = unsafe { nb_flash_entry(OP_PROGRAM, a, 0) };
        if e != 0 {
            return Err(e);
        }
        a += HOME_BLOCK;
    }
    let marker = CLEANMARKER.len() as u32;
    let mut a = REGION_START;
    while a < REGION_END {
        let n = a - XIP_BASE + XIP_NOCACHE_NOALLOC;
        let same = (0..marker).all(|k| {
            // SAFETY: the uncached XIP alias of the /home region.
            unsafe { read_volatile((n + k) as *const u8) == CLEANMARKER[k as usize] }
        });
        if !same || !blank(a + marker, HOME_BLOCK - marker) {
            return Err(-5);
        }
        a += HOME_BLOCK;
    }
    Ok(())
}
