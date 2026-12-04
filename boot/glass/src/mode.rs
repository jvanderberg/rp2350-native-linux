//! The video modes. The HSTX sends two bits per lane per clk_hstx cycle and
//! ten bits per pixel, so the pixel clock is clk_hstx / 5, and clk_hstx is
//! clk_sys divided by a whole number (1 to 3, `hstx_div`). The USB PLL
//! stays at 48 MHz for the USB port, so each mode needs one CPU speed; all
//! of them have the same one, so Linux can change the mode (`glassmode`).
//! The timings start from the standard ones (and the PicoMite HDMI
//! firmware's), with the blanking fitted to the pixel clock.
//!
//! The order is the board config's (`Config::display` is an index into
//! `MODES`, plus one): new modes go at the end.

/// One axis of a mode: the active pixels (or lines), then the front porch,
/// the sync pulse and the back porch. `positive`: the sync pulse is high.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Axis {
    pub active: u16,
    pub front: u16,
    pub sync: u16,
    pub back: u16,
    pub positive: bool,
}

impl Axis {
    pub const fn total(&self) -> u32 {
        self.active as u32 + self.front as u32 + self.sync as u32 + self.back as u32
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Mode {
    /// As setup shows it.
    pub name: &'static str,
    /// The CPU speed (clk_sys) the mode runs at.
    pub cpu_khz: u32,
    /// clk_hstx = clk_sys / hstx_div.
    pub hstx_div: u8,
    pub h: Axis,
    pub v: Axis,
}

impl Mode {
    pub const fn pixel_hz(&self) -> u32 {
        self.cpu_khz / self.hstx_div as u32 * 1000 / 5
    }
    /// The refresh rate in mHz.
    pub const fn refresh_mhz(&self) -> u32 {
        (self.pixel_hz() as u64 * 1000 / (self.h.total() as u64 * self.v.total() as u64)) as u32
    }
    #[inline(always)]
    pub const fn width(&self) -> usize {
        self.h.active as usize
    }
    #[inline(always)]
    pub const fn height(&self) -> usize {
        self.v.active as usize
    }
}

const fn ax(active: u16, front: u16, sync: u16, back: u16, positive: bool) -> Axis {
    Axis {
        active,
        front,
        sync,
        back,
        positive,
    }
}

/// All at 336 MHz, so the mode can change while Linux runs (no new CPU
/// speed): the flash and PSRAM at 112 MHz (the most is 116, at 348 MHz),
/// with the horizontal blanking stretched or shrunk so the line rate and
/// refresh are the standard mode's. Not 348 MHz: its clocks (348, 174,
/// 116 MHz) all have a harmonic at 2436 MHz, Wi-Fi channel 6, and with the
/// HDMI lines toggling at them the radio couldn't find its network.
pub const MODES: [Mode; 5] = [
    // 33.6 MHz, 1066 x 525 (31.5 kHz)
    Mode {
        name: "640x480 at 60 Hz",
        cpu_khz: 336_000,
        hstx_div: 2,
        h: ax(640, 16, 96, 314, false),
        v: ax(480, 10, 2, 33, false),
    },
    // 33.6 MHz, 1088 x 517 (30.9 kHz), the PicoMite's timing
    Mode {
        name: "848x480 at 60 Hz",
        cpu_khz: 336_000,
        hstx_div: 2,
        h: ax(848, 16, 112, 112, true),
        v: ax(480, 8, 6, 23, true),
    },
    // 67.2 MHz, 1390 x 806 (48.3 kHz)
    Mode {
        name: "1024x768 at 60 Hz",
        cpu_khz: 336_000,
        hstx_div: 1,
        h: ax(1024, 24, 136, 206, false),
        v: ax(768, 3, 6, 29, false),
    },
    // 67.2 MHz, 1493 x 750 (45 kHz)
    Mode {
        name: "1280x720 at 60 Hz",
        cpu_khz: 336_000,
        hstx_div: 1,
        h: ax(1280, 32, 40, 141, true),
        v: ax(720, 5, 5, 20, true),
    },
    // CEA's 720p30: lines twice as long as at 60 Hz, so core 1 has twice
    // the time to draw them. 67.2 MHz, 2987 x 750 (22.5 kHz; TVs and
    // capture cards take it, not every monitor)
    Mode {
        name: "1280x720 at 30 Hz",
        cpu_khz: 336_000,
        hstx_div: 1,
        h: ax(1280, 1447, 40, 220, true),
        v: ax(720, 5, 5, 20, true),
    },
];

/// The mode the board config's `display` value names (1-based; 0 is off).
pub fn by_config(display: u8) -> Option<&'static Mode> {
    MODES.get(usize::from(display).checked_sub(1)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::LINES_PER_BLOCK;

    #[test]
    fn refresh_rates() {
        let want = [60_038, 59_733, 59_983, 60_012, 29_996];
        for (m, w) in MODES.iter().zip(want) {
            let r = m.refresh_mhz();
            assert!(r.abs_diff(w) < 20, "{}: {} mHz", m.name, r);
        }
    }

    /// The HSTX's clock (clk_sys / hstx_div) drives eight pins: none of its
    /// harmonics may fall in the 2.4 GHz Wi-Fi band.
    #[test]
    fn clear_of_wifi() {
        for m in &MODES {
            let hstx = m.cpu_khz / u32::from(m.hstx_div);
            for k in 1..40 {
                let f = k * hstx;
                assert!(
                    !(2_400_000..=2_484_000).contains(&f),
                    "{} at {} MHz: {} MHz",
                    m.name,
                    m.cpu_khz / 1000,
                    f / 1000
                );
            }
        }
    }

    /// One CPU speed for all: the mode changes without a new clock.
    #[test]
    fn one_speed() {
        assert!(MODES.iter().all(|m| m.cpu_khz == MODES[0].cpu_khz));
    }

    #[test]
    fn shapes() {
        for m in &MODES {
            assert!(
                (m.v.active as usize).is_multiple_of(LINES_PER_BLOCK),
                "{}",
                m.name
            );
            assert!(m.h.active % 4 == 0, "{}", m.name);
            assert!((1..=3).contains(&m.hstx_div));
            assert!(m.pixel_hz() <= 75_000_000);
            // the HSTX's run-length count is 12 bits
            assert!(u32::from(m.h.back) + u32::from(m.h.active) < 4096);
        }
    }
}
