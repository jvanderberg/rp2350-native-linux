// SPDX-License-Identifier: MIT
//! The TI TLV320DAC3100's setup for the boot stub's audio (boot/src/sound.rs,
//! boot/synth): 16-bit stereo, standard (Philips) I2S at 32 kHz, the codec
//! an I2S slave (the PIO sends BCLK and LRC), its clocks from a 12 MHz
//! MCLK (the RP2350's crystal, out on a clock output pin). The boot stub
//! runs `SETUP` over I2C (boot/src/codec.rs) before Linux starts.
//!
//! The codec's PLL makes 98.304 MHz of MCLK, which divides to exactly
//! 32 kHz (`CLOCKS`), so the DAC runs from the crystal, as the PIO's I2S
//! does: clk_sys is the crystal times a whole number, and the PIO's divider
//! (clk_sys / 4.096 MHz) a whole number of 1/256ths at every CPU speed, so
//! the two agree. The PLL can't take BCLK instead: the PIO's BCLK is too
//! jittery for it to lock (Adafruit's TLV320 driver finds the same on the
//! Fruit Jam, adafruit_tlv320.py).
//!
//! `SETUP` follows the datasheet's order (TLV320DAC3100, SLAS678, "Typical
//! Programming Sequence"): a software reset; the clocks; the outputs, the
//! headphones and the speaker both, at the levels Adafruit's driver gives
//! the Fruit Jam's bundled speaker and earbuds (quiet-ish); then the DACs
//! powered and unmuted. Linux has the I2C bus afterwards, so the volume can
//! be changed there (`VOLUME`).

#![no_std]

/// The codec's I2C address.
pub const ADDR: u8 = 0x18;
/// Its MCLK: the RP2350's crystal.
pub const MCLK_HZ: u32 = 12_000_000;
/// The I2S engine's rate (boot/synth's `SAMPLE_HZ`).
pub const SAMPLE_HZ: u32 = 32_000;

/// The clock tree from MCLK (the datasheet's "Clock Generation and PLL"):
/// PLL_CLK = MCLK x R x J.D / P, then DAC_CLK = PLL_CLK / NDAC,
/// DAC_MOD_CLK = DAC_CLK / MDAC, DAC_FS = DAC_MOD_CLK / DOSR.
#[derive(Clone, Copy, Debug)]
pub struct Clocks {
    pub p: u8,
    pub r: u8,
    pub j: u8,
    /// J's fraction, in 1/10000ths.
    pub d: u16,
    pub ndac: u8,
    pub mdac: u8,
    pub dosr: u16,
}

/// 12 MHz x 8.192 = 98.304 MHz; / 12 / 2 = 4.096 MHz (DAC_MOD_CLK);
/// / 128 = 32 kHz. Linux's table has the same for 12 MHz and 32 kHz
/// (sound/soc/codecs/tlv320aic31xx.c, `aic31xx_divs`).
pub const CLOCKS: Clocks = Clocks {
    p: 1,
    r: 1,
    j: 8,
    d: 1920,
    ndac: 12,
    mdac: 2,
    dosr: 128,
};

impl Clocks {
    /// PLL_CLK from `mclk`, in Hz.
    pub const fn pll_hz(&self, mclk: u32) -> u64 {
        mclk as u64 * self.r as u64 * (self.j as u64 * 10_000 + self.d as u64)
            / 10_000
            / self.p as u64
    }

    /// DAC_MOD_CLK, in Hz.
    pub const fn mod_hz(&self, mclk: u32) -> u64 {
        self.pll_hz(mclk) / self.ndac as u64 / self.mdac as u64
    }

    /// The sample rate, in Hz.
    pub const fn fs_hz(&self, mclk: u32) -> u64 {
        self.mod_hz(mclk) / self.dosr as u64
    }
}

/// Page 0 and page 1 registers `SETUP` writes (page 0 register 0 selects
/// the page).
pub mod reg {
    pub const PAGE: u8 = 0x00;
    // page 0
    pub const RESET: u8 = 0x01;
    pub const CLKMUX: u8 = 0x04;
    pub const PLL_PR: u8 = 0x05;
    pub const PLL_J: u8 = 0x06;
    pub const PLL_D_MSB: u8 = 0x07;
    pub const PLL_D_LSB: u8 = 0x08;
    pub const NDAC: u8 = 0x0b;
    pub const MDAC: u8 = 0x0c;
    pub const DOSR_MSB: u8 = 0x0d;
    pub const DOSR_LSB: u8 = 0x0e;
    pub const IFACE1: u8 = 0x1b;
    pub const DAC_SETUP: u8 = 0x3f;
    pub const DAC_MUTE: u8 = 0x40;
    pub const DAC_LVOL: u8 = 0x41;
    pub const DAC_RVOL: u8 = 0x42;
    /// DAC flag register 1 (read only): bit 7 the left DAC powered, 5 HPL,
    /// 4 the speaker, 3 the right DAC, 1 HPR.
    pub const DAC_FLAGS: u8 = 0x25;
    // page 1
    pub const HP_DRIVERS: u8 = 0x1f;
    pub const SPK_AMP: u8 = 0x20;
    pub const OUT_ROUTING: u8 = 0x23;
    pub const HPL_VOL: u8 = 0x24;
    pub const HPR_VOL: u8 = 0x25;
    pub const SPK_VOL: u8 = 0x26;
    pub const HPL_DRIVER: u8 = 0x28;
    pub const HPR_DRIVER: u8 = 0x29;
    pub const SPK_DRIVER: u8 = 0x2a;
}

/// `reg::DAC_FLAGS`' bits for both DACs powered, which they are only with
/// their clocks running (MCLK, the PLL, NDAC and MDAC).
pub const DACS_POWERED: u8 = 0x88;

/// One step of a setup.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Step {
    /// `val` into register `reg` of page `page`.
    Write { page: u8, reg: u8, val: u8 },
    /// A pause, in ms.
    WaitMs(u8),
}

const fn w(page: u8, reg: u8, val: u8) -> Step {
    Step::Write { page, reg, val }
}

/// Bit 7 of the PLL, NDAC and MDAC registers, and of the DAC setup's
/// channels: powered.
const ON: u8 = 0x80;

/// The DACs' digital volume: 0.5 dB steps, two's complement (+24 to
/// -63.5 dB). -20 dB with the analog levels below is Adafruit's quiet
/// start; Linux can change it (page 0, registers 0x41 and 0x42), e.g.
/// `i2cset -y 0 0x18 0x00 0x00; i2cset -y 0 0x18 0x41 0xe8` for -12 dB on
/// the left.
pub const VOLUME: i8 = -40;
/// The headphones' analog volume: -20.1 dB (datasheet table "Analog Volume
/// Control for Headphone and Speaker Outputs", step 40), routed.
const HP_VOL: u8 = 0x80 | 40;
/// The speaker's: -10 dB (step 20), routed.
const SPK_VOL: u8 = 0x80 | 20;

/// The setup, from a hardware reset.
pub const SETUP: &[Step] = &[
    // software reset, then the clocks: PLL_CLKIN = MCLK, CODEC_CLKIN =
    // PLL_CLK; the PLL's dividers, then the PLL on and locked; NDAC, MDAC
    // and DOSR; standard I2S, 16 bits, BCLK and WCLK inputs
    w(0, reg::RESET, 0x01),
    Step::WaitMs(10),
    w(0, reg::CLKMUX, 0x03),
    w(0, reg::PLL_PR, CLOCKS.p << 4 | CLOCKS.r),
    w(0, reg::PLL_J, CLOCKS.j),
    w(0, reg::PLL_D_MSB, (CLOCKS.d >> 8) as u8),
    w(0, reg::PLL_D_LSB, CLOCKS.d as u8),
    w(0, reg::PLL_PR, ON | CLOCKS.p << 4 | CLOCKS.r),
    Step::WaitMs(10),
    w(0, reg::NDAC, ON | CLOCKS.ndac),
    w(0, reg::MDAC, ON | CLOCKS.mdac),
    w(0, reg::DOSR_MSB, (CLOCKS.dosr >> 8) as u8),
    w(0, reg::DOSR_LSB, CLOCKS.dosr as u8),
    w(0, reg::IFACE1, 0x00),
    // the outputs: the headphone drivers on (common mode 1.65 V; bit 2
    // reserved, 1), the left and right DACs to their mixers, the
    // headphones +6 dB and unmuted, the speaker +12 dB and unmuted, the
    // speaker amplifier on (bits 2:1 reserved, 11), their volumes
    w(1, reg::HP_DRIVERS, 0xc0 | 0b10 << 3 | 0x04),
    w(1, reg::OUT_ROUTING, 0x44),
    w(1, reg::HPL_DRIVER, 6 << 3 | 0x04),
    w(1, reg::HPR_DRIVER, 6 << 3 | 0x04),
    w(1, reg::HPL_VOL, HP_VOL),
    w(1, reg::HPR_VOL, HP_VOL),
    w(1, reg::SPK_DRIVER, (12 / 6 - 1) << 3 | 0x04),
    w(1, reg::SPK_AMP, ON | 0x06),
    w(1, reg::SPK_VOL, SPK_VOL),
    // the DACs: on, left from the left channel and right from the right,
    // their volume, then unmuted
    w(0, reg::DAC_SETUP, 0xc0 | 0b01 << 4 | 0b01 << 2),
    w(0, reg::DAC_LVOL, VOLUME as u8),
    w(0, reg::DAC_RVOL, VOLUME as u8),
    w(0, reg::DAC_MUTE, 0x00),
];

#[cfg(test)]
mod tests {
    use super::*;

    /// The clock tree's limits (the datasheet's PLL and DAC clock tables).
    #[test]
    fn clocks_make_the_rate_within_the_limits() {
        let c = CLOCKS;
        assert_eq!(c.fs_hz(MCLK_HZ), u64::from(SAMPLE_HZ));
        // exact: no remainder anywhere down the tree
        assert_eq!(
            c.pll_hz(MCLK_HZ),
            u64::from(SAMPLE_HZ) * u64::from(c.dosr) * u64::from(c.mdac) * u64::from(c.ndac)
        );
        // PLL with a fraction (D != 0): 10-20 MHz in, R 1, J 4-11, 80-110 MHz out
        let pin = u64::from(MCLK_HZ) / u64::from(c.p);
        assert!(c.d != 0 && (10_000_000..=20_000_000).contains(&pin));
        assert!(c.r == 1 && (4..=11).contains(&c.j) && c.d <= 9999);
        assert!((80_000_000..=110_000_000).contains(&c.pll_hz(MCLK_HZ)));
        // DAC_MOD_CLK at most 6.758 MHz; DOSR x fs 2.8-6.2 MHz
        assert!(c.mod_hz(MCLK_HZ) <= 6_758_000);
        let osr_hz = u64::from(c.dosr) * u64::from(SAMPLE_HZ);
        assert!((2_800_000..=6_200_000).contains(&osr_hz));
        // processing block PRB_P1 (the default): MDAC x DOSR / 32 >= its
        // resource class, 8; filter A wants DOSR a multiple of 8
        assert!(u32::from(c.mdac) * u32::from(c.dosr) / 32 >= 8);
        assert_eq!(c.dosr % 8, 0);
        assert!((1..=127).contains(&c.ndac) && (1..=127).contains(&c.mdac));
        assert!((1..=1023).contains(&c.dosr));
    }

    fn writes() -> impl Iterator<Item = (usize, u8, u8, u8)> {
        SETUP.iter().enumerate().filter_map(|(i, s)| match *s {
            Step::Write { page, reg, val } => Some((i, page, reg, val)),
            Step::WaitMs(_) => None,
        })
    }

    fn at(page: u8, reg: u8, pred: impl Fn(u8) -> bool) -> usize {
        writes()
            .find(|&(_, p, r, v)| p == page && r == reg && pred(v))
            .map(|(i, ..)| i)
            .unwrap_or_else(|| panic!("no write to page {page} register {reg:#04x}"))
    }

    /// The datasheet's order: reset first; the PLL's dividers before it
    /// is on, it on before NDAC and MDAC, they before the DACs; the
    /// outputs before the DACs; unmuted last.
    #[test]
    fn setup_is_in_order() {
        assert_eq!(
            SETUP[0],
            Step::Write {
                page: 0,
                reg: reg::RESET,
                val: 1
            }
        );
        let pll_on = at(0, reg::PLL_PR, |v| v & ON != 0);
        for r in [reg::PLL_J, reg::PLL_D_MSB, reg::PLL_D_LSB, reg::CLKMUX] {
            assert!(at(0, r, |_| true) < pll_on);
        }
        let dac_on = at(0, reg::DAC_SETUP, |v| v & 0xc0 == 0xc0);
        for r in [reg::NDAC, reg::MDAC] {
            let i = at(0, r, |v| v & ON != 0);
            assert!(pll_on < i && i < dac_on);
        }
        assert!(matches!(SETUP[pll_on + 1], Step::WaitMs(ms) if ms >= 10));
        for r in [reg::HP_DRIVERS, reg::SPK_AMP, reg::OUT_ROUTING] {
            assert!(at(1, r, |_| true) < dac_on);
        }
        let (last, ..) = writes().last().unwrap();
        assert_eq!(at(0, reg::DAC_MUTE, |v| v == 0), last);
        assert!(writes().all(|(_, p, r, _)| p <= 1 && r != reg::PAGE));
    }

    /// The register values the clocks and levels say.
    #[test]
    fn setup_values() {
        let d = |r| {
            writes()
                .find(|&(_, p, q, _)| p == 0 && q == r)
                .map(|(.., v)| u16::from(v))
                .unwrap()
        };
        assert_eq!(d(reg::PLL_J), 8);
        assert_eq!(d(reg::PLL_D_MSB) << 8 | d(reg::PLL_D_LSB), 1920);
        assert_eq!(d(reg::DOSR_MSB) << 8 | d(reg::DOSR_LSB), 128);
        assert_eq!(d(reg::NDAC), 0x80 | 12);
        assert_eq!(d(reg::MDAC), 0x80 | 2);
        // -20 dB in 0.5 dB steps
        assert_eq!(d(reg::DAC_LVOL), 0xd8);
        assert_eq!(VOLUME as u8, 0xd8);
    }
}
