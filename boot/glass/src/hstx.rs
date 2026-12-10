//! What the HSTX is told: its register values and the command lists of a
//! line (RP2350 datasheet, 12.11, "HSTX"; the TMDS words are those of the
//! Pico SDK's dvi_out_hstx_encoder example).
//!
//! The command expander reads 32-bit words: a command (bits 15:12) with a
//! count (11:0), then its data. `RAW_REPEAT n, w` sends the raw 30-bit
//! word w (three 10-bit TMDS control symbols) for n pixels; `TMDS n`
//! encodes the next n pixels from the words that follow, two RGB565
//! pixels to a word, the leftmost in the low half.
//!
//! A line starts with its front porch: front porch, sync, back porch, then
//! the active pixels (or more blanking).

use crate::mode::{Axis, Mode};

pub const CMD_RAW_REPEAT: u32 = 0x1 << 12;
pub const CMD_TMDS: u32 = 0x2 << 12;
pub const CMD_TMDS_REPEAT: u32 = 0x3 << 12;
pub const CMD_NOP: u32 = 0xf << 12;

/// The four TMDS control symbols, by (C1 << 1) | C0; on lane 0, C0 is
/// HSYNC and C1 VSYNC.
const TMDS_CTRL: [u32; 4] = [0x354, 0x0ab, 0x154, 0x2ab];

/// The raw word for the blanking with VSYNC `v` and HSYNC `h` (lanes 1 and 2
/// carry C0 = C1 = 0).
pub const fn sync_word(v: bool, h: bool) -> u32 {
    TMDS_CTRL[((v as usize) << 1) | h as usize] | TMDS_CTRL[0] << 10 | TMDS_CTRL[0] << 20
}

/// The level of a sync signal inside (`pulse`) or outside its pulse.
const fn level(a: &Axis, pulse: bool) -> bool {
    pulse == a.positive
}

/// Words in a blanking line's list, and in an active line's header.
pub const BLANK_WORDS: usize = 7;
pub const HEADER_WORDS: usize = 7;

/// A blanking line: inside the vertical sync pulse or not.
pub const fn blank_line(m: &Mode, vsync: bool) -> [u32; BLANK_WORDS] {
    let v = level(&m.v, vsync);
    let (idle, pulse) = (level(&m.h, false), level(&m.h, true));
    [
        CMD_RAW_REPEAT | m.h.front as u32,
        sync_word(v, idle),
        CMD_RAW_REPEAT | m.h.sync as u32,
        sync_word(v, pulse),
        CMD_RAW_REPEAT | (m.h.back as u32 + m.h.active as u32),
        sync_word(v, idle),
        CMD_NOP,
    ]
}

/// The start of an active line, before its pixels.
pub const fn active_header(m: &Mode) -> [u32; HEADER_WORDS] {
    let v = level(&m.v, false);
    let (idle, pulse) = (level(&m.h, false), level(&m.h, true));
    [
        CMD_RAW_REPEAT | m.h.front as u32,
        sync_word(v, idle),
        CMD_RAW_REPEAT | m.h.sync as u32,
        sync_word(v, pulse),
        CMD_RAW_REPEAT | m.h.back as u32,
        sync_word(v, idle),
        CMD_TMDS | m.h.active as u32,
    ]
}

// ---- registers ------------------------------------------------------------------

/// CSR: the command expander on, 2 bits out per clk_hstx (DDR), 5 shifts
/// of 2 per 10-bit symbol, and the clock pair at one period per pixel.
pub const CSR: u32 = 1 << 0 | 1 << 1 | 2 << 8 | 5 << 16 | 5 << 28;
/// EXPAND_SHIFT for RGB565: two pixels to a word, 16 bits apart, the
/// first in the low half; raw data one word at a time.
pub const EXPAND_SHIFT: u32 = 2 << 24 | 16 << 16 | 1 << 8;
/// EXPAND_TMDS for RGB565: lane 2 (red) bits 15:11 (rotated right by 8),
/// lane 1 (green) 10:5 (by 3), lane 0 (blue) 4:0 (by 29, left by 3).
pub const EXPAND_TMDS: u32 = 4 << 21 | 8 << 16 | 5 << 13 | 3 << 8 | 4 << 5 | 29;

/// BITn: SEL_P (4:0), SEL_N (12:8), INV (16), CLK (17).
const BIT_INV: u32 = 1 << 16;
const BIT_CLK: u32 = 1 << 17;

/// The GPIOs the HSTX drives: GP12 to GP19 are its outputs 0 to 7.
pub const FIRST_PIN: u8 = 12;
pub const PINS: u8 = 8;

/// The pins of the pairs, as the + pin of each, in the order clock, D0, D1,
/// D2; each pair's - pin is the other pin of its even/odd pair (GP12/13,
/// GP14/15, ...). The DVI Sock (and the Pico DVI Sock layout): D0+ GP12,
/// CK+ GP14, D2+ GP16, D1+ GP18.
pub const DVI_SOCK: [u8; 4] = [14, 12, 18, 16];

/// Adafruit's 22-pin HSTX FPC (Feather RP2350, SparkFun IoT RedBoard
/// RP2350) with an HSTX-to-DVI adapter (Adafruit's, SparkFun's BOB-28468):
/// D2+ GP12 (FPC pin 11), CK+ GP14 (14), D1+ GP16 (17), D0+ GP18 (20), from
/// the RedBoard's J11 and the SparkFun breakout's J1 in their KiCad sources.
pub const ADAFRUIT_HSTX: [u8; 4] = [14, 18, 16, 12];

/// The other pin of `p`'s pair.
pub const fn partner(p: u8) -> u8 {
    p ^ 1
}

/// Whether `pins` (+ pins of CK, D0, D1, D2) are four different pairs of
/// GP12-GP19.
pub fn check_pins(pins: [u8; 4]) -> Result<(), &'static str> {
    if pins
        .iter()
        .any(|&p| !(FIRST_PIN..FIRST_PIN + PINS).contains(&p))
    {
        return Err("HDMI pins must be GP12 to GP19");
    }
    for i in 0..4 {
        for j in 0..i {
            if pins[i] / 2 == pins[j] / 2 {
                return Err("two HDMI lanes on one pair of pins");
            }
        }
    }
    Ok(())
}

/// BIT0..BIT7 for `pins` (checked with `check_pins`).
pub fn bit_regs(pins: [u8; 4]) -> [u32; PINS as usize] {
    let mut r = [0u32; PINS as usize];
    let [ck, data @ ..] = pins;
    let out = |p: u8| usize::from(p - FIRST_PIN);
    r[out(ck)] = BIT_CLK;
    r[out(partner(ck))] = BIT_CLK | BIT_INV;
    for (lane, &p) in data.iter().enumerate() {
        let sel = (lane as u32 * 10) | (lane as u32 * 10 + 1) << 8;
        r[out(p)] = sel;
        r[out(partner(p))] = sel | BIT_INV;
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mode::MODES;

    /// Pixels a command list takes, and how many TMDS pixels it wants.
    fn pixels(words: &[u32]) -> (u32, u32) {
        let (mut raw, mut tmds, mut i) = (0, 0, 0);
        while i < words.len() {
            let w = words[i];
            match w & 0xf000 {
                CMD_RAW_REPEAT => {
                    raw += w & 0xfff;
                    i += 2;
                }
                CMD_TMDS => {
                    tmds += w & 0xfff;
                    i += 1;
                }
                CMD_NOP => i += 1,
                _ => panic!("command {w:#x}"),
            }
        }
        (raw, tmds)
    }

    #[test]
    fn lines_are_whole() {
        for m in &MODES {
            for vs in [false, true] {
                let (raw, tmds) = pixels(&blank_line(m, vs));
                assert_eq!((raw, tmds), (m.h.total(), 0), "{}", m.name);
            }
            let (raw, tmds) = pixels(&active_header(m));
            assert_eq!(raw + tmds, m.h.total(), "{}", m.name);
            assert_eq!(tmds, u32::from(m.h.active));
        }
    }

    #[test]
    fn sync_levels() {
        // 640x480: both pulses low
        let m = &MODES[0];
        let b = blank_line(m, false);
        assert_eq!(b[1], sync_word(true, true));
        assert_eq!(b[3], sync_word(true, false));
        assert_eq!(blank_line(m, true)[3], sync_word(false, false));
        // 1280x720: both high
        let m = &MODES[3];
        assert_eq!(blank_line(m, true)[3], sync_word(true, true));
        assert_eq!(active_header(m)[1], sync_word(false, false));
    }

    #[test]
    fn pins() {
        assert!(check_pins(DVI_SOCK).is_ok());
        assert!(check_pins(ADAFRUIT_HSTX).is_ok());
        assert!(check_pins([14, 15, 18, 16]).is_err());
        assert!(check_pins([11, 12, 18, 16]).is_err());
        // a lane's bit register: its two bits' sources
        let lane = |a: u32, b: u32| a | b << 8;
        let r = bit_regs(DVI_SOCK);
        assert_eq!(r[2], BIT_CLK);
        assert_eq!(r[3], BIT_CLK | BIT_INV);
        assert_eq!(r[0], lane(0, 1));
        assert_eq!(r[1], lane(0, 1) | BIT_INV);
        assert_eq!(r[6], lane(10, 11));
        assert_eq!(r[4], lane(20, 21));
        // the + pin odd: its - pin is the one below
        let r = bit_regs([15, 13, 19, 17]);
        assert_eq!(r[3], BIT_CLK);
        assert_eq!(r[2], BIT_CLK | BIT_INV);
    }

    #[test]
    fn registers_match_the_sdk_example() {
        // dvi_out_hstx_encoder.c
        assert_eq!(CSR, 0x5005_0203);
    }

    /// Each lane's TMDS encoder takes the top NBITS of its 8 bits, after
    /// the pixel word is rotated right by ROT: red, green and blue of an
    /// RGB565 pixel there.
    #[test]
    fn rgb565_lanes() {
        let lane = |l: u32, px: u32| {
            let f = EXPAND_TMDS >> (8 * l);
            let (rot, nbits) = (f & 31, (f >> 5 & 7) + 1);
            (px.rotate_right(rot) & 0xff) >> (8 - nbits)
        };
        // red, green, blue
        let px = 0b10101 << 11 | 0b110011 << 5 | 0b01101;
        assert_eq!(
            (lane(2, px), lane(1, px), lane(0, px)),
            (0b10101, 0b110011, 0b01101)
        );
        // two pixels a word, the first in the low half
        assert_eq!((EXPAND_SHIFT >> 24 & 31, EXPAND_SHIFT >> 16 & 31), (2, 16));
    }
}
