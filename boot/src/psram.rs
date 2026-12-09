// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Josh Vanderberg
//! RP2350 QMI CS1 PSRAM initialization and memory probing.
//!
//! Written from the RP2350 Datasheet (Chapter 12.14, QMI) and the AP Memory
//! APS6404L-3SQR-SN QPI PSRAM datasheet:
//! - Probe CS1 in direct serial mode: exit QPI (`0xF5`), read device ID (`0x9F`)
//!   and verify the Known Good Die byte (`0x5D`).
//! - Reset (`0x66`, `0x99`), enter QPI (`0x35`), and configure QMI window M1
//!   for Quad Fast Read (`0xEB`, 6 wait cycles) and Quad Write (`0x38`) with
//!   `tCEM <= 8 us`, `tCPH >= 18 ns`, and 1024-byte page breaks.
//! - Enable `XIP_CTRL.WRITABLE_M1` and determine capacity by address-wrap
//!   probing through the untranslated, uncached alias (`0x1D00_0000`).

use core::arch::asm;
use core::ptr::{read_volatile, write_volatile};

use crate::board::qmi_clkdiv;

/// QMI register block (RP2350 Datasheet §12.14.6).
const QMI_BASE: usize = 0x400d_0000;
const ATOMIC_SET: usize = 0x2000;
const ATOMIC_CLR: usize = 0x3000;

const QMI_DIRECT_CSR: usize = QMI_BASE;
const QMI_DIRECT_TX: usize = QMI_BASE + 0x04;
const QMI_DIRECT_RX: usize = QMI_BASE + 0x08;
const QMI_M1_TIMING: usize = QMI_BASE + 0x20;
const QMI_M1_RFMT: usize = QMI_BASE + 0x24;
const QMI_M1_RCMD: usize = QMI_BASE + 0x28;
const QMI_M1_WFMT: usize = QMI_BASE + 0x2c;
const QMI_M1_WCMD: usize = QMI_BASE + 0x30;

const XIP_CTRL_REG: usize = 0x400c_8000;
const XIP_WRITABLE_M1: u32 = 1 << 11;
const XIP_MAINT_BASE: usize = 0x1800_0000;
const XIP_CACHE_SIZE: usize = 16 * 1024;
const XIP_CACHE_LINE: usize = 8;

// QMI DIRECT_CSR fields
const DIRECT_EN: u32 = 1 << 0;
const DIRECT_BUSY: u32 = 1 << 1;
const DIRECT_CS1N: u32 = 1 << 3;
const DIRECT_TXEMPTY: u32 = 1 << 11;
const DIRECT_RXEMPTY: u32 = 1 << 16;
const DIRECT_CLKDIV_SHIFT: u32 = 22;

// QMI DIRECT_TX fields
const DIRECT_TX_QUAD: u32 = 2 << 16;
const DIRECT_TX_OE: u32 = 1 << 19;
const DIRECT_TX_NOPUSH: u32 = 1 << 20;

// APS6404L SPI/QPI opcodes (APS6404L Datasheet Table 3)
const OP_FAST_READ_QUAD: u32 = 0xeb;
const OP_QUAD_WRITE: u32 = 0x38;
const OP_ENTER_QUAD: u32 = 0x35;
const OP_EXIT_QUAD: u32 = 0xf5;
const OP_RESET_EN: u32 = 0x66;
const OP_RESET_MEM: u32 = 0x99;
const OP_READ_ID: u32 = 0x9f;
const APS_KGD_VALID: u8 = 0x5d;

/// Maximum direct-mode SCK frequency during ID probe and reset (5 MHz).
const DIRECT_MAX_SCK_HZ: u32 = 5_000_000;

/// Maximum M1 XIP window size (16 MiB).
const MAX_PSRAM_BYTES: u32 = 16 << 20;

/// Untranslated, uncached alias of XIP CS1 (bypasses XIP cache and ATRANS4-7).
const PSRAM_ALIAS_NOTRANS: usize = 0x1d00_0000;

/// M1_RFMT: quad width on prefix/addr/suffix/dummy/data, 8-bit prefix, 6 quad
/// dummy cycles (24 bits) for APS6404L Fast Read Quad (`0xEB`).
const M1_QUAD_READ_FMT: u32 = (6 << 16) | (1 << 12) | (2 << 8) | (2 << 6) | (2 << 4) | (2 << 2) | 2;

/// M1_WFMT: quad width on prefix/addr/suffix/dummy/data, 8-bit prefix, 0 dummy
/// cycles for APS6404L Quad Write (`0x38`).
const M1_QUAD_WRITE_FMT: u32 = (1 << 12) | (2 << 8) | (2 << 6) | (2 << 4) | (2 << 2) | 2;

const _: () = {
    assert!(M1_QUAD_READ_FMT == 0x0006_12aa);
    assert!(M1_QUAD_WRITE_FMT == 0x0000_12aa);
    assert!(compute_m1_timing(150_000_000, 116_000_000).1 == 0x61a0_3202);
    assert!(compute_m1_timing(336_000_000, 116_000_000).1 == 0x61d0_7403);
    assert!(compute_m1_timing(348_000_000, 116_000_000).1 == 0x61d2_7403);
};

/// Detected PSRAM geometry and QMI configuration.
#[allow(dead_code)]
#[derive(Clone, Copy, Debug)]
pub struct Psram {
    /// Chip-select GPIO pin.
    pub cs: u8,
    /// Raw 8-byte device ID (`[mfid, kgd, eid0..eid5]`).
    pub id: [u8; 8],
    /// Detected capacity in bytes.
    pub size: u32,
    pub clkdiv: u32,
    pub sck_hz: u32,
    /// Value programmed into `QMI.M1_TIMING`.
    pub timing: u32,
}

#[allow(dead_code)]
#[derive(Clone, Copy, Debug)]
pub enum PsramError {
    /// No PSRAM chip responded with a valid Known Good Die byte.
    NotFound,
}

#[inline(always)]
fn reg_read(addr: usize) -> u32 {
    // SAFETY: fixed RP2350 peripheral or uncached PSRAM address.
    unsafe { read_volatile(addr as *const u32) }
}

#[inline(always)]
fn reg_write(addr: usize, val: u32) {
    // SAFETY: fixed RP2350 peripheral or uncached PSRAM address.
    unsafe { write_volatile(addr as *mut u32, val) }
}

#[inline(always)]
fn sync_barrier() {
    // SAFETY: architectural memory and instruction barriers only.
    unsafe { asm!("dsb sy", "isb sy") };
}

#[inline(always)]
fn ram_delay_cycles(mut count: u32) {
    while count != 0 {
        // SAFETY: no-op delay loop kept inline in SRAM.
        unsafe { asm!("nop", options(nomem, nostack)) };
        count = count.wrapping_sub(1);
    }
}

#[inline(always)]
fn drain_rx() {
    while reg_read(QMI_DIRECT_CSR) & DIRECT_RXEMPTY == 0 {
        let _ = reg_read(QMI_DIRECT_RX);
    }
}

#[inline(always)]
fn wait_direct_idle() {
    while reg_read(QMI_DIRECT_CSR) & DIRECT_BUSY != 0 {
        drain_rx();
    }
}

#[inline(always)]
fn wait_tx_empty() {
    while reg_read(QMI_DIRECT_CSR) & DIRECT_TXEMPTY == 0 {}
    while reg_read(QMI_DIRECT_CSR) & DIRECT_BUSY != 0 {}
}

#[inline(always)]
fn enter_direct(div: u32) {
    reg_write(QMI_DIRECT_CSR, (div << DIRECT_CLKDIV_SHIFT) | DIRECT_EN);
    wait_direct_idle();
    drain_rx();
}

#[inline(always)]
fn leave_direct() {
    reg_write(QMI_DIRECT_CSR + ATOMIC_CLR, DIRECT_EN | DIRECT_CS1N);
    while reg_read(QMI_DIRECT_CSR) & (DIRECT_EN | DIRECT_BUSY) != 0 {}
    sync_barrier();
}

#[inline(always)]
fn send_only_cmd(tx_word: u32) {
    reg_write(QMI_DIRECT_CSR + ATOMIC_SET, DIRECT_CS1N);
    reg_write(QMI_DIRECT_TX, tx_word | DIRECT_TX_NOPUSH);
    wait_tx_empty();
    reg_write(QMI_DIRECT_CSR + ATOMIC_CLR, DIRECT_CS1N);
    // Guarantee CE# high time >= APS6404L tCPH (18 ns) at up to 348 MHz.
    ram_delay_cycles(48);
}

/// Discard all XIP cache lines (invalidate by set/way without writeback) and
/// disable M1 writes so stale dirty PSRAM lines from a core-0-only warm reset
/// cannot write back while CS1 is being probed or reconfigured.
fn discard_xip_cache_and_m1_writes() {
    reg_write(XIP_CTRL_REG + ATOMIC_CLR, XIP_WRITABLE_M1);
    let mut off = 0usize;
    while off < XIP_CACHE_SIZE {
        // SAFETY: XIP maintenance window, op 0 (invalidate by set/way).
        unsafe { write_volatile((XIP_MAINT_BASE + off) as *mut u8, 0) };
        off += XIP_CACHE_LINE;
    }
    sync_barrier();
}

/// Probe CS1 in SRAM (cannot fetch from flash while QMI direct mode is active):
/// exit QPI if previously enabled, then issue SPI Read ID (`0x9F` + 3 address
/// dummy bytes) and capture 8 ID bytes into `out`.
#[inline(never)]
#[unsafe(link_section = ".data.ram_func")]
fn ram_read_device_id(direct_div: u32, out: &mut [u8; 8]) {
    let primask: u32;
    // SAFETY: save/mask interrupts so no handler can fetch from flash during direct mode.
    unsafe { asm!("mrs {}, PRIMASK", "cpsid i", out(reg) primask, options(nomem, nostack)) };

    enter_direct(direct_div);

    // Ensure chip is in 1-bit SPI mode even after a warm/debugger reset.
    send_only_cmd(DIRECT_TX_OE | DIRECT_TX_QUAD | OP_EXIT_QUAD);
    drain_rx();

    // 0x9F + 3 dummy address bytes (NOPUSH), then 8 clocked read bytes.
    reg_write(QMI_DIRECT_CSR + ATOMIC_SET, DIRECT_CS1N);
    reg_write(QMI_DIRECT_TX, OP_READ_ID | DIRECT_TX_NOPUSH);
    wait_tx_empty();
    let mut d = 0u32;
    while d < 3 {
        reg_write(QMI_DIRECT_TX, DIRECT_TX_NOPUSH);
        wait_tx_empty();
        d = d.wrapping_add(1);
    }
    let ptr = out.as_mut_ptr();
    let mut idx = 0usize;
    while idx < 8 {
        reg_write(QMI_DIRECT_TX, 0);
        wait_tx_empty();
        // SAFETY: `idx < 8` is strictly within `out: &mut [u8; 8]`.
        unsafe { write_volatile(ptr.wrapping_add(idx), reg_read(QMI_DIRECT_RX) as u8) };
        idx = idx.wrapping_add(1);
    }

    leave_direct();
    // SAFETY: restore saved PRIMASK after direct mode is cleanly exited.
    unsafe { asm!("msr PRIMASK, {}", in(reg) primask, options(nomem, nostack)) };
}

/// Reset PSRAM, switch it to QPI mode, and program QMI M1 for quad XIP access.
/// Executes from SRAM so no flash fetches occur during direct mode.
#[inline(never)]
#[unsafe(link_section = ".data.ram_func")]
fn ram_enable_quad_m1(direct_div: u32, m1_timing: u32) {
    let primask: u32;
    // SAFETY: save/mask interrupts so no handler can fetch from flash during direct mode.
    unsafe { asm!("mrs {}, PRIMASK", "cpsid i", out(reg) primask, options(nomem, nostack)) };

    enter_direct(direct_div);
    send_only_cmd(OP_RESET_EN);
    send_only_cmd(OP_RESET_MEM);
    // Guarantee reset recovery >= APS6404L tRST (50 ns) before Enter Quad.
    ram_delay_cycles(200);
    send_only_cmd(OP_ENTER_QUAD);
    leave_direct();

    reg_write(QMI_M1_TIMING, m1_timing);
    reg_write(QMI_M1_RFMT, M1_QUAD_READ_FMT);
    reg_write(QMI_M1_RCMD, OP_FAST_READ_QUAD);
    reg_write(QMI_M1_WFMT, M1_QUAD_WRITE_FMT);
    reg_write(QMI_M1_WCMD, OP_QUAD_WRITE);
    reg_write(XIP_CTRL_REG + ATOMIC_SET, XIP_WRITABLE_M1);

    // Read back registers to ensure all writes commit before returning to flash.
    let _ = reg_read(QMI_M1_WCMD);
    let _ = reg_read(XIP_CTRL_REG);
    sync_barrier();
    // SAFETY: restore saved PRIMASK after direct mode and M1 setup complete.
    unsafe { asm!("msr PRIMASK, {}", in(reg) primask, options(nomem, nostack)) };
}

const fn clamp_u64(val: u64, lo: u64, hi: u64) -> u32 {
    if val < lo {
        lo as u32
    } else if val > hi {
        hi as u32
    } else {
        val as u32
    }
}

/// Compute `QMI.M1_TIMING` for APS6404L at `sys_hz` with SCK <= `qmi_max_hz`.
///
/// Datasheet limits:
/// - `tCEM <= 8 us` -> `MAX_SELECT` in units of 64 `clk_sys` cycles, minus 2
///   units (128 `clk_sys` cycles) so an in-progress cache-line access finishes
///   before `tCEM` expires (RP2350 Datasheet §12.14.6).
/// - `tCPH >= 18 ns` -> `MIN_DESELECT` in `clk_sys` cycles (ceil).
/// - `RXDELAY` in half-`clk_sys` cycles (RP2350 Datasheet §12.14.3.1): 2 at
///   nominal <= 150 MHz, scaling with `clkdiv + 1` above 150 MHz to cover pad
///   and PSRAM output-valid round-trip delay.
/// - `PAGEBREAK = 2` (1024-byte PSRAM page boundary).
/// - `COOLDOWN = 1`, `SELECT_HOLD = 3`.
const fn compute_m1_timing(sys_hz: u32, qmi_max_hz: u32) -> (u32, u32) {
    let clkdiv = clamp_u64(qmi_clkdiv(sys_hz, qmi_max_hz) as u64, 1, 255);
    let max_select = clamp_u64((sys_hz as u64 * 8) / 64_000_000, 3, 63) - 2;
    let min_deselect = clamp_u64((sys_hz as u64 * 18).div_ceil(1_000_000_000), 1, 31);
    let rxdelay = if sys_hz > 150_000_000 {
        if clkdiv + 1 < 7 { clkdiv + 1 } else { 7 }
    } else {
        2
    };
    let timing = (1 << 30)
        | (2 << 28)
        | (3 << 23)
        | (max_select << 17)
        | (min_deselect << 12)
        | (rxdelay << 8)
        | clkdiv;
    (clkdiv, timing)
}

/// Determine PSRAM size by verifying offset 0 is readable/writable and finding
/// the smallest power-of-two offset (1 MiB..16 MiB) that either aliases address
/// 0 or is not backed by RAM, via the untranslated, uncached alias. Returns 0
/// if offset 0 fails to retain writes (e.g., QPI bus error).
fn probe_capacity() -> u32 {
    const MARK_A: u32 = 0xa55a_3cc3;
    const MARK_B: u32 = !MARK_A;

    reg_write(PSRAM_ALIAS_NOTRANS, MARK_A);
    if reg_read(PSRAM_ALIAS_NOTRANS) != MARK_A {
        return 0;
    }
    reg_write(PSRAM_ALIAS_NOTRANS, MARK_B);
    if reg_read(PSRAM_ALIAS_NOTRANS) != MARK_B {
        return 0;
    }

    let mut stride = 1u32 << 20;
    while stride < MAX_PSRAM_BYTES {
        reg_write(PSRAM_ALIAS_NOTRANS, MARK_A);
        reg_write(PSRAM_ALIAS_NOTRANS + stride as usize, MARK_B);
        let v0 = reg_read(PSRAM_ALIAS_NOTRANS);
        let vs = reg_read(PSRAM_ALIAS_NOTRANS + stride as usize);
        if v0 == MARK_B {
            reg_write(PSRAM_ALIAS_NOTRANS, 0);
            return stride;
        }
        if v0 != MARK_A {
            return 0;
        }
        if vs != MARK_B {
            reg_write(PSRAM_ALIAS_NOTRANS, 0);
            return stride;
        }
        reg_write(PSRAM_ALIAS_NOTRANS + stride as usize, 0);
        stride <<= 1;
    }
    reg_write(PSRAM_ALIAS_NOTRANS, 0);
    MAX_PSRAM_BYTES
}

/// Probe for PSRAM on GPIO `cs` (one of `pins::CS1_PINS`). Leaves `cs`
/// configured as `XIP_CS1` if a chip answers, or releases it otherwise.
pub fn psram_probe(cs: u8, sys_hz: u32) -> Option<[u8; 8]> {
    crate::pins::set_function(cs, crate::pins::FUNC_XIP_CS1);
    let direct_div = sys_hz.div_ceil(DIRECT_MAX_SCK_HZ).clamp(1, 255);
    let mut id = [0u8; 8];
    ram_read_device_id(direct_div, &mut id);
    if id[1] == APS_KGD_VALID {
        Some(id)
    } else {
        crate::pins::release(cs);
        None
    }
}

/// Bring up PSRAM on `cs` (or the first responding pin in `candidates`) and map
/// it writable at `0x1100_0000` (cached) / `0x1500_0000` (uncached), with SCK
/// at most `qmi_max_hz`.
pub fn psram_init(
    cs: Option<u8>,
    candidates: &[u8],
    sys_hz: u32,
    qmi_max_hz: u32,
) -> Result<Psram, PsramError> {
    discard_xip_cache_and_m1_writes();
    let tries = cs.as_ref().map(core::slice::from_ref).unwrap_or(candidates);
    let Some((cs, id)) = tries
        .iter()
        .find_map(|&p| psram_probe(p, sys_hz).map(|id| (p, id)))
    else {
        return Err(PsramError::NotFound);
    };
    let direct_div = sys_hz.div_ceil(DIRECT_MAX_SCK_HZ).clamp(1, 255);
    let (clkdiv, timing) = compute_m1_timing(sys_hz, qmi_max_hz);
    ram_enable_quad_m1(direct_div, timing);
    let size = probe_capacity();
    if size == 0 {
        crate::pins::release(cs);
        return Err(PsramError::NotFound);
    }
    Ok(Psram {
        cs,
        id,
        size,
        clkdiv,
        sck_hz: sys_hz / clkdiv,
        timing: reg_read(QMI_M1_TIMING),
    })
}

/// Write and read back all `size` bytes of PSRAM twice (address-dependent
/// pattern and its bitwise complement) via the untranslated uncached alias.
/// Reports progress every 256 KiB; returns `Err((offset, wrote, read))` on
/// mismatch.
pub fn psram_test(size: u32, mut progress: impl FnMut(u32)) -> Result<(), (u32, u32, u32)> {
    const STEP: u32 = 256 << 10;
    let len = size & !3;
    let word = |off: u32, pass: u32| {
        let v = off.wrapping_mul(0x9e37_79b9) ^ off.rotate_left(16) ^ 0x5a5a_c3c3;
        if pass == 0 { v } else { !v }
    };
    for pass in 0..2 {
        let mut off = 0;
        while off < len {
            reg_write(PSRAM_ALIAS_NOTRANS + off as usize, word(off, pass));
            off += 4;
            if off % STEP == 0 {
                progress(pass * len + off / 2);
            }
        }
        let mut off = 0;
        while off < len {
            let got = reg_read(PSRAM_ALIAS_NOTRANS + off as usize);
            if got != word(off, pass) {
                return Err((off, word(off, pass), got));
            }
            off += 4;
            if off % STEP == 0 {
                progress(pass * len + len / 2 + off / 2);
            }
        }
    }
    Ok(())
}
