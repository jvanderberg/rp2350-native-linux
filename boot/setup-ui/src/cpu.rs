// SPDX-License-Identifier: MIT
//! CPU presets, QMI clock divider, and SD card clock math (pure, no registers).

use core::fmt;

/// A CPU speed: core voltage and system PLL (12 MHz crystal * vco_mhz / 12 / pd1 / pd2).
#[derive(Clone, Copy, Debug)]
pub struct CpuPreset {
    pub khz: u32,
    pub vsel: u32,
    pub mv: u32,
    pub vco_mhz: u32,
    pub pd1: u8,
    pub pd2: u8,
}

/// CPU speeds indexed by the config's `cpu` field (append-only; `ORDER` sorts them).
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

/// The preset index for `khz`.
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

/// Format kHz as MHz: e.g. 336_000 -> "336", 112_500 -> "112.5".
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

/// Flash/PSRAM QMI SCK divider: smallest integer divider yielding <= `max_hz`.
pub const fn qmi_clkdiv(sys_hz: u32, max_hz: u32) -> u32 {
    sys_hz.div_ceil(max_hz)
}

// ---- SD card clock math (mirrors boot/src/sd.rs) -----------------------------

const HALF_MAX: u32 = 16;
const PHASE_MIN_PS: u64 = 5_500;

fn phase_ok(cycles: u32, hz: u32) -> bool {
    u64::from(cycles) * 1_000_000_000_000 >= PHASE_MIN_PS * u64::from(hz)
}

fn pl022_bit_min(freq_in: u32) -> u32 {
    (1..=127).find(|&k| phase_ok(k, freq_in)).unwrap_or(127) * 2
}

fn pio_halves(bit: u32) -> (u32, u32) {
    let high = (bit / 2).max(2);
    (bit - high, high)
}

fn pio_bit_min(pio_hz: u32) -> u32 {
    (3..2 * HALF_MAX)
        .find(|&b| {
            let (l, h) = pio_halves(b);
            phase_ok(l.min(h), pio_hz)
        })
        .unwrap_or(2 * HALF_MAX)
}

/// SD card clock in Hz for setting `level` (`SD_SAFE..=SD_SUPER`), on hardware
/// SPI (`spi == true`) or PIO0 (`spi == false`), at `sys_hz`.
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
