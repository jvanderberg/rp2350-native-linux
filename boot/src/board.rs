// SPDX-License-Identifier: MIT AND BSD-3-Clause
//! RP2350 board support: clocks, flash timing, TIMER0, BOOTSEL, and PSRAM
//! re-exports (`crate::psram`).
//!
//! - Clocks: one of `CPU_PRESETS` (the board config picks it): voltage
//!   first, then flash timing that is safe at every preset, then the PLL
//!   (the order PicoMite uses), then the flash at the preset's speed.
//! - PSRAM on QMI CS1, on whichever of GP0, GP8, GP19 or GP47 the board
//!   config says, or the first that answers (implemented in `crate::psram`).
//! - TIMER0.DBGPAUSE, which otherwise stops the timer whenever a debugger
//!   halts a core.
//!
//! Licensing & attribution:
//! - Original Rust integration and RP2350 clock/boot support:
//!   Copyright (c) 2026 Josh Vanderberg, licensed under MIT (`../../LICENSE`).
//! - `vreg_set_voltage` is ported from `pico-sdk` (`src/rp2_common/hardware_vreg`,
//!   <https://github.com/raspberrypi/pico-sdk>),
//!   Copyright (c) 2020 Raspberry Pi (Trading) Ltd.,
//!   licensed under BSD-3-Clause (`../LICENSE-BSD-3-Clause`).

use core::arch::asm;
use core::ptr::{read_volatile, write_volatile};

use rp235x_hal as hal;

pub use crate::psram::{Psram, psram_init, psram_test};

pub const XTAL_HZ: u32 = 12_000_000;

/// A CPU speed: the core voltage and the system PLL (12 MHz crystal x
/// `vco_mhz / 12`, then / `pd1` / `pd2`). clk_sys = clk_peri = `khz`.
#[derive(Clone, Copy)]
pub struct CpuPreset {
    pub khz: u32,
    /// POWMAN VREG VSEL: 0.55 V + 0.05 V per step (0b01011 = 1.10 V, the
    /// chip's default; at most 0b01111 = 1.30 V without unlocking more)
    pub vsel: u32,
    pub mv: u32,
    pub vco_mhz: u32,
    pub pd1: u8,
    pub pd2: u8,
}

/// The CPU speeds setup offers, by the index the board config keeps (new
/// ones go at the end; `ORDER` sorts them for setup). The first five, the
/// chip's stock 150 MHz up to the 348 MHz this board has run at since
/// bring-up (exact 350 is not reachable from a 12 MHz crystal), are tested
/// on the board (docs/boot-and-io.md, "CPU speed"). The last is the HDMI
/// display's (glass::mode::MODES), five times its pixel clocks.
pub const CPU_PRESETS: [CpuPreset; 6] = [
    CpuPreset {
        khz: 150_000,
        vsel: 0b01011,
        mv: 1100,
        vco_mhz: 1500,
        pd1: 5,
        pd2: 2,
    },
    CpuPreset {
        khz: 200_000,
        vsel: 0b01011,
        mv: 1100,
        vco_mhz: 1200,
        pd1: 6,
        pd2: 1,
    },
    CpuPreset {
        khz: 250_000,
        vsel: 0b01100,
        mv: 1150,
        vco_mhz: 1500,
        pd1: 6,
        pd2: 1,
    },
    CpuPreset {
        khz: 300_000,
        vsel: 0b01100,
        mv: 1150,
        vco_mhz: 1500,
        pd1: 5,
        pd2: 1,
    },
    CpuPreset {
        khz: 348_000,
        vsel: 0b01111,
        mv: 1300,
        vco_mhz: 1044,
        pd1: 3,
        pd2: 1,
    },
    CpuPreset {
        khz: 336_000,
        vsel: 0b01101,
        mv: 1200,
        vco_mhz: 1344,
        pd1: 4,
        pd2: 1,
    },
];
/// `CPU_PRESETS` indices, slowest first.
pub const ORDER: [u8; 6] = [0, 1, 2, 3, 5, 4];
/// Presets tested on the board (the rest are offered for the display's modes).
#[allow(dead_code)]
pub const TESTED: usize = 5;
const _: () = {
    let mut i = 0;
    while i < CPU_PRESETS.len() {
        let p = CPU_PRESETS[i];
        assert!(
            p.vco_mhz.is_multiple_of(12) && p.vco_mhz * 1000 / p.pd1 as u32 / p.pd2 as u32 == p.khz
        );
        assert!(p.vco_mhz >= 750 && p.vco_mhz <= 1600 && p.pd1 >= p.pd2 && p.vsel <= 0b01111);
        assert!(p.mv == 550 + 50 * p.vsel);
        if i > 0 {
            assert!(CPU_PRESETS[ORDER[i] as usize].khz > CPU_PRESETS[ORDER[i - 1] as usize].khz);
        }
        i += 1;
    }
    // every display mode has its speed here
    let mut m = 0;
    while m < glass::mode::MODES.len() {
        assert!(preset_for(glass::mode::MODES[m].cpu_khz).is_some());
        m += 1;
    }
};

/// The preset that runs at `khz`.
pub const fn preset_for(khz: u32) -> Option<u8> {
    let mut i = 0;
    while i < CPU_PRESETS.len() {
        if CPU_PRESETS[i].khz == khz {
            return Some(i as u8);
        }
        i += 1;
    }
    None
}

/// A speed in MHz as setup shows it: "283.2", "348".
pub struct Mhz(pub u32);
impl core::fmt::Display for Mhz {
    fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
        write!(f, "{}", self.0 / 1000)?;
        if !self.0.is_multiple_of(1000) {
            write!(f, ".{}", self.0 % 1000 / 100)?;
        }
        Ok(())
    }
}

/// The flash's and the PSRAM's SCK: clk_sys over the smallest divider that
/// gives at most `max_hz` (`Config::qmi_max_hz`: 116 MHz, or 88 MHz
/// reduced; the PSRAM is specified to 109 MHz; it and the flash have run
/// at 116 MHz at 348 / 3 since bring-up).
pub const fn qmi_clkdiv(sys_hz: u32, max_hz: u32) -> u32 {
    sys_hz.div_ceil(max_hz)
}

// ---- registers (values from the RP2350 datasheet) --------------------------

const SET: usize = 0x2000;

const QMI: usize = 0x400d_0000;
const M0_TIMING: usize = QMI + 0x0c;

/// TIMER0.DBGPAUSE: resets to 7, which pauses the timer whenever a core is
/// halted by the debugger and skews every timing below. Cleared at start.
const TIMER0_DBGPAUSE: usize = 0x400b_002c;

mod powman {
    pub const VREG_CTRL: usize = 0x4010_0004;
    pub const VREG: usize = 0x4010_000c;
    pub const PASSWORD: u32 = 0x5afe_0000;
    pub const VREG_CTRL_UNLOCK: u32 = 1 << 13;
    pub const VREG_UPDATE_IN_PROGRESS: u32 = 1 << 15;
    pub const VREG_VSEL_LSB: u32 = 4;
    pub const VREG_VSEL_BITS: u32 = 0x1f0;
}

// ---- raw register access (always inlined so RAM functions stay in RAM) -----

#[inline(always)]
fn rd(addr: usize) -> u32 {
    // SAFETY: fixed, valid RP2350 peripheral address.
    unsafe { read_volatile(addr as *const u32) }
}

#[inline(always)]
fn wr(addr: usize, v: u32) {
    // SAFETY: fixed, valid RP2350 peripheral address.
    unsafe { write_volatile(addr as *mut u32, v) }
}

// The function below changes flash timing, so it must not fetch from flash:
// it lives in SRAM and calls nothing. Interrupts are never enabled in this
// program, so no masking is needed.

/// Flash (M0) timing valid at every preset: COOLDOWN=1, RXDELAY=2,
/// MIN_DESELECT=6, CLKDIV=4 (87 MHz at 348; PicoMite's value above 288 MHz).
const M0_TIMING_SLOW: u32 = 0x4000_6204;
/// Flash (M0) timing at `sys_hz` with SCK at most `max_hz`: COOLDOWN=1,
/// MIN_DESELECT=6, CLKDIV from `qmi_clkdiv`, and RXDELAY (half system clocks) at least 5.7 ns (5.75 to
/// 7.5 ns over the presets). At 348 MHz
/// that is 0x4000_6403: CLKDIV=3, 116 MHz, the PSRAM's clock on the same
/// bus; RXDELAY 2 to 7 all read the flash correctly there and 1 does not,
/// and 4 is the PSRAM's value too. Kernel text misses are flash reads, so
/// this takes about 17% off a pipe round trip at 348 MHz
/// (docs/performance.md, "Flash").
fn m0_timing_fast(sys_hz: u32, max_hz: u32) -> u32 {
    let clkdiv = qmi_clkdiv(sys_hz, max_hz);
    let rxdelay = (sys_hz / 1_000_000 * 114)
        .div_ceil(10_000)
        .min(2 * clkdiv - 1);
    1 << 30 | 6 << 12 | rxdelay << 8 | clkdiv
}

#[inline(never)]
#[unsafe(link_section = ".data.ram_func")]
fn flash_timing(t: u32) {
    wr(M0_TIMING, t);
    rd(M0_TIMING);
    for _ in 0..1000 {
        // SAFETY: no-op.
        unsafe { asm!("nop") };
    }
}

// SPDX-SnippetBegin
// SPDX-SnippetCopyrightText: Copyright (c) 2020 Raspberry Pi (Trading) Ltd.
// SPDX-License-Identifier: BSD-3-Clause
/// Port of the Pico SDK's vreg_set_voltage for RP2350 (POWMAN).
fn vreg_set_voltage(vsel: u32) {
    use powman::*;
    wr(VREG_CTRL + SET, PASSWORD | VREG_CTRL_UNLOCK);
    while rd(VREG) & VREG_UPDATE_IN_PROGRESS != 0 {}
    let cur = rd(VREG) & 0xffff & !VREG_VSEL_BITS;
    wr(VREG, PASSWORD | cur | vsel << VREG_VSEL_LSB);
    while rd(VREG) & VREG_UPDATE_IN_PROGRESS != 0 {}
}
// SPDX-SnippetEnd

/// The flash at `sys_hz` with SCK at most `max_hz` again (setup may have
/// changed the setting).
pub fn flash_clock(sys_hz: u32, max_hz: u32) {
    flash_timing(m0_timing_fast(sys_hz, max_hz));
}

/// The peripherals `init_clocks` takes over.
pub struct ClockPeripherals {
    pub xosc: hal::pac::XOSC,
    pub clocks: hal::pac::CLOCKS,
    pub pll_sys: hal::pac::PLL_SYS,
    pub pll_usb: hal::pac::PLL_USB,
}

/// Bring up the clocks at `cpu` (see the module docs), the flash's SCK at
/// most `qmi_max_hz`, and return the clock manager.
pub fn init_clocks(
    cpu: &CpuPreset,
    qmi_max_hz: u32,
    p: ClockPeripherals,
    resets: &mut hal::pac::RESETS,
    watchdog: &mut hal::Watchdog,
) -> hal::clocks::ClocksManager {
    let ClockPeripherals {
        xosc,
        clocks,
        pll_sys,
        pll_usb,
    } = p;
    use fugit::RateExtU32;
    use hal::pll::{common_configs::PLL_USB_48MHZ, setup_pll_blocking};
    let xosc = hal::xosc::setup_xosc_blocking(xosc, XTAL_HZ.Hz()).unwrap();
    watchdog.enable_tick_generation((XTAL_HZ / 1_000_000) as u16);
    vreg_set_voltage(cpu.vsel);
    // let the new voltage settle before the clock goes up (the SDK waits
    // too): at least 1 ms at any clock the boot ROM leaves
    cortex_m::asm::delay(150_000);
    flash_timing(M0_TIMING_SLOW);
    let mut clocks = hal::clocks::ClocksManager::new(clocks);
    let pll = hal::pll::PLLConfig {
        vco_freq: cpu.vco_mhz.MHz(),
        refdiv: 1,
        post_div1: cpu.pd1,
        post_div2: cpu.pd2,
    };
    let pll_sys = setup_pll_blocking(
        pll_sys,
        xosc.operating_frequency(),
        pll,
        &mut clocks,
        resets,
    )
    .unwrap();
    let pll_usb = setup_pll_blocking(
        pll_usb,
        xosc.operating_frequency(),
        PLL_USB_48MHZ,
        &mut clocks,
        resets,
    )
    .unwrap();
    clocks.init_default(&xosc, &pll_sys, &pll_usb).unwrap();
    flash_timing(m0_timing_fast(cpu.khz * 1000, qmi_max_hz));
    clocks
}

/// Keep TIMER0 running while a debugger halts a core (DBGPAUSE resets to 7).
pub fn timer_ignore_debug_halt() {
    wr(TIMER0_DBGPAUSE, 0);
}

// ---- USB BOOTSEL -------------------------------------------------------------

/// Watchdog SCRATCH0 (kept across a debugger reset; the bootrom's reboot
/// handling uses SCRATCH4..7).
const WATCHDOG_SCRATCH0: usize = 0x400d_800c;
/// A debugger writes this to SCRATCH0 and resets the chip to ask the
/// firmware for USB BOOTSEL (see `bootsel_if_requested`).
pub const BOOTSEL_MAGIC: u32 = 0xb007_5e1c;

/// Reboot into the bootrom's USB BOOTSEL mode (picotool / mass storage).
pub fn reboot_to_bootsel() -> ! {
    hal::reboot::reboot(
        hal::reboot::RebootKind::BootSel {
            picoboot_disabled: false,
            msd_disabled: false,
        },
        hal::reboot::RebootArch::Arm,
    )
}

/// Reset core 1 (PSM FRCE_OFF.PROC1, on and off again), so it waits in the
/// boot ROM for `Multicore::spawn`, and free the SIO spinlocks. It isn't
/// left held off: with core 1 forced off the chip's SWD port doesn't answer
/// at all, so a debugger can't attach during the countdown or setup. A reset of
/// core 0 alone (a debugger's, or SYSRESETREQ) can leave core 1 running its
/// I/O loop: using the spinlocks, the code in SRAM that `copy_core1_text`
/// rewrites, and the clocks, pins and QMI this stub sets up again.
pub fn core1_hold() {
    // SAFETY: PSM register, before anything else uses the PSM.
    let psm = unsafe { &*hal::pac::PSM::ptr() };
    psm.frce_off().modify(|_, w| w.proc1().set_bit());
    while !psm.frce_off().read().proc1().bit_is_set() {}
    // SAFETY: core 1 is held in reset, so no spinlock is in use.
    unsafe { hal::sio::spinlock_reset() };
    // out of reset again, into the boot ROM's wait for a launch
    psm.frce_off().modify(|_, w| w.proc1().clear_bit());
}

/// Go to BOOTSEL if a debugger asked for it via `BOOTSEL_MAGIC`.
pub fn bootsel_if_requested() {
    // SAFETY: watchdog scratch register.
    unsafe {
        if read_volatile(WATCHDOG_SCRATCH0 as *const u32) == BOOTSEL_MAGIC {
            write_volatile(WATCHDOG_SCRATCH0 as *mut u32, 0);
            reboot_to_bootsel();
        }
    }
}
