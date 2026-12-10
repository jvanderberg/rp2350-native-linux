//! What one boot tells the next, in POWMAN's scratch registers (they keep
//! their values through the watchdog's chip resets, which is how Linux
//! reboots, and are cleared by a power-on reset; RP2350 datasheet 5.2.3):
//!
//! - SCRATCH0, boots without success: `BOOTS_MAGIC | n`. The stub adds one
//!   as it starts; Linux zeroes it once its init runs (/proc/rp2350/boot_ok,
//!   written by /sbin/overlay-init), and setup sets it to one (this boot).
//!   Two in a row that didn't get there open setup instead of a third, at
//!   the stock CPU speed.
//! - SCRATCH1, a request for the next boot: `REQ_SETUP` (Linux's `reboot
//!   config`, /proc/rp2350/next_boot, or setup's Reboot to setup) opens
//!   setup; `REQ_NO_COUNTDOWN` (setup's Reboot) skips the countdown once; `REQ_BOOTSEL` (`reboot
//!   bootsel`) goes to the bootrom's USB BOOTSEL mode (`bootsel_if_requested`).
//!
//! linux/mach-rp2350/board.c has the same values.
//!
//! The watchdog (`watchdog_arm`, about 16.7 s) runs from the stub's start,
//! so a CPU speed that hangs the stub resets the board and counts as a
//! failed boot: the countdown and setup feed it while they wait. Just
//! before Linux the stub starts it again when the device tree says the
//! kernel feeds it (`/chosen/rp2350,boot-watchdog`), and stops it if not.
//! board.c feeds it until boot_ok, for at most two minutes, then stops it,
//! so a kernel that hangs, panics, or doesn't get to init resets the board
//! and counts as a failed boot.

use core::ptr::{read_volatile, write_volatile};

const POWMAN_SCRATCH0: usize = 0x4010_00b0;
const POWMAN_SCRATCH1: usize = 0x4010_00b4;
const BOOTS_MAGIC: u32 = 0xb007_0000;
const BOOTS_MASK: u32 = 0xffff_0000;
pub const REQ_SETUP: u32 = 0x5345_5455; // "UTES"
pub const REQ_NO_COUNTDOWN: u32 = 0x534b_4950; // "PIKS"
pub const REQ_BOOTSEL: u32 = 0x4c45_5342; // "BSEL"
/// Linux staged a validated 1024-byte RPCF config at `STAGED_CONFIG_ADDR`:
/// core 0 commits it to flash at stock clocks before core 1 starts, then reboots.
pub const REQ_APPLY_CONFIG: u32 = 0x4346_4721; // "!GFC"
/// Same as `REQ_APPLY_CONFIG`, then opens pre-boot BIOS setup after reboot.
pub const REQ_APPLY_SETUP: u32 = 0x4346_4753; // "SGFC"
/// SRAM handoff slot (IO + 0x2000, read before `io::init()` zeroes IO).
pub const STAGED_CONFIG_ADDR: usize = 0x2006_a000;
/// Failed boots in a row after which setup opens.
pub const FAILED_BOOTS_MAX: u32 = 2;

const WATCHDOG_CTRL: usize = 0x400d_8000;
const WATCHDOG_LOAD: usize = 0x400d_8004;
const WATCHDOG_ENABLE: u32 = 1 << 30;
const WATCHDOG_TRIGGER: u32 = 1 << 31;
const WATCHDOG_LOAD_MAX: u32 = 0x00ff_ffff;
/// PSM WDSEL: what a watchdog reset resets: every domain but the ring and
/// crystal oscillators (as board.c's restart).
const PSM_WDSEL: usize = 0x4001_8008;
const WDSEL_ALL_BUT_OSC: u32 = 0x01ff_ffff & !(1 << 2 | 1 << 3);
const REG_CLR: usize = 0x3000;

fn rd(a: usize) -> u32 {
    // SAFETY: a POWMAN scratch, watchdog or PSM register.
    unsafe { read_volatile(a as *const u32) }
}
fn wr(a: usize, v: u32) {
    // SAFETY: as rd.
    unsafe { write_volatile(a as *mut u32, v) }
}

/// Boots since the last one that got to Linux's init.
pub fn failed_boots() -> u32 {
    let v = rd(POWMAN_SCRATCH0);
    if v & BOOTS_MASK == BOOTS_MAGIC {
        v & !BOOTS_MASK
    } else {
        0
    }
}

pub fn set_failed_boots(n: u32) {
    wr(POWMAN_SCRATCH0, BOOTS_MAGIC | n.min(0xffff));
}

/// Linux asked for BOOTSEL (`reboot bootsel`): the bootrom's USB mass
/// storage and picotool, from the stub's first steps.
pub fn bootsel_if_requested() {
    if rd(POWMAN_SCRATCH1) == REQ_BOOTSEL {
        wr(POWMAN_SCRATCH1, 0);
        crate::board::reboot_to_bootsel();
    }
}

/// Read the pending next-boot request without clearing it.
pub fn peek_request() -> u32 {
    rd(POWMAN_SCRATCH1)
}

/// The request for this boot, taken (cleared) as it is read.
pub fn take_request() -> u32 {
    let r = rd(POWMAN_SCRATCH1);
    wr(POWMAN_SCRATCH1, 0);
    r
}

pub fn request_next(r: u32) {
    wr(POWMAN_SCRATCH1, r);
}

/// A reboot (watchdog reset) can leave the watchdog counting: stop it.
pub fn watchdog_off() {
    wr(WATCHDOG_CTRL + REG_CLR, WATCHDOG_ENABLE);
}

/// Start the watchdog at its longest for Linux to feed (board.c).
pub fn watchdog_arm() {
    wr(PSM_WDSEL, WDSEL_ALL_BUT_OSC);
    wr(WATCHDOG_LOAD, WATCHDOG_LOAD_MAX);
    wr(WATCHDOG_CTRL, rd(WATCHDOG_CTRL) | WATCHDOG_ENABLE);
}

/// Start the watchdog's count again (while the stub waits for a key).
pub fn watchdog_feed() {
    wr(WATCHDOG_LOAD, WATCHDOG_LOAD_MAX);
}

/// A whole-chip reset (as board.c's restart).
pub fn reboot() -> ! {
    wr(PSM_WDSEL, WDSEL_ALL_BUT_OSC);
    wr(WATCHDOG_CTRL, WATCHDOG_TRIGGER);
    loop {
        cortex_m::asm::nop();
    }
}
