// SPDX-License-Identifier: MIT
//! CPU presets, QMI clock divider, and SD card clock math (pure, no
//! registers): the boot stub sets its clocks and runs its SD bus from these,
//! and setup shows them, before boot and from Linux alike.

use core::fmt;

/// A CPU speed: the core voltage and the system PLL (12 MHz crystal x
/// `vco_mhz / 12`, then / `pd1` / `pd2`). clk_sys = clk_peri = `khz`.
#[derive(Clone, Copy, Debug)]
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

/// A speed in kHz shown in MHz as setup shows it: 336_000 -> "336",
/// 112_500 -> "112.5".
pub struct Mhz(pub u32);
impl fmt::Display for Mhz {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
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

// ---- SD card clock math (the boot stub's SD bus, boot/src/sd.rs) -------------

/// A PIO SD bit's half takes up to this many PIO cycles (the delay field
/// holds 15 with one side-set bit; see boot/src/sd.rs, `Pio::program`).
pub const HALF_MAX: u32 = 16;
/// SCK low or high lasts at least this long, in ps, whatever the dividers
/// allow: the card asks for 7 ns at 50 MHz, and 5.75 ns (87 MHz at
/// 348 MHz) has run on both test boards.
pub const PHASE_MIN_PS: u64 = 5_500;

/// Whether `cycles` of a `hz` clock last `PHASE_MIN_PS`.
pub fn phase_ok(cycles: u32, hz: u32) -> bool {
    u64::from(cycles) * 1_000_000_000_000 >= PHASE_MIN_PS * u64::from(hz)
}

/// The fewest clk_peri cycles a PL022 bit takes: an even number (half low,
/// half high), each half `phase_ok`.
pub fn pl022_bit_min(freq_in: u32) -> u32 {
    (1..=127).find(|&k| phase_ok(k, freq_in)).unwrap_or(127) * 2
}

/// A PIO SD bit's cycles with SCK low and high: half each (the odd one
/// low, MOSI's setup), at least two high.
pub fn pio_halves(bit: u32) -> (u32, u32) {
    let high = (bit / 2).max(2);
    (bit - high, high)
}

/// The fewest cycles a PIO SD bit takes at a PIO clock of `pio_hz`: at
/// least 3, each half `phase_ok`.
pub fn pio_bit_min(pio_hz: u32) -> u32 {
    (3..2 * HALF_MAX)
        .find(|&b| {
            let (l, h) = pio_halves(b);
            phase_ok(l.min(h), pio_hz)
        })
        .unwrap_or(2 * HALF_MAX)
}

/// The clock to ask the card for at SD card clock setting `level`
/// (`config::SD_*`), on an SPI block (`spi`, clk_peri = clk_sys) or PIO0
/// at clk_sys `sys_hz`: clk_sys over the cycles a bit takes (rounded up,
/// so the bus picks that count). Safe and Slow are at most 12.5 and
/// 25 MHz, in the card's default-speed mode; Normal at most 50 MHz, in
/// high-speed mode (CMD6), which at 150 MHz on PIO0 is a 3-cycle bit, SCK
/// low 6.7 ns (the card asks for 7); Fast a bit's cycle (PIO0) or two (the PL022's
/// even count) shorter than Normal; Super the shortest bit
/// (`PHASE_MIN_PS`). Fast and Super above 50 MHz are an overclock.
pub fn sd_level_hz(level: i8, spi: bool, sys_hz: u32) -> u32 {
    use crate::config::{SD_FAST, SD_SAFE, SD_SLOW, SD_SUPER};
    let (min, step) = if spi {
        (pl022_bit_min(sys_hz), 2)
    } else {
        (pio_bit_min(sys_hz), 1)
    };
    let cycles = |hz: u32| {
        let n = sys_hz.div_ceil(hz);
        (if spi { n.next_multiple_of(2) } else { n }).max(min)
    };
    let normal = cycles(sdcard::HIGH_HZ);
    let n = match level {
        SD_SAFE => cycles(12_500_000),
        SD_SLOW => cycles(sdcard::DEFAULT_HZ),
        SD_FAST => normal.saturating_sub(step).max(min),
        SD_SUPER => min,
        _ => normal,
    };
    sys_hz.div_ceil(n)
}
