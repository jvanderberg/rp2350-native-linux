//! 8-voice waveform / tone synthesizer at 32 kHz.
//!
//! Supports square, sine, triangle, sawtooth, and pitched LFSR noise with
//! duration, linear frequency slide (for laser/retro SFX), and linear decay.

use crate::SAMPLE_HZ;
use crate::tables::QSINE;

/// 2^32 / (32000 * 256) * 65536 = 34,359,738.368 -> exact phase increment
/// per 1/256 Hz unit when shifted right by 16.
const PHASE_PER_Q8_FP: u64 = 34_359_738;
const SAMPLES_PER_MS: u32 = SAMPLE_HZ / 1000;

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Wave {
    Off = 0,
    Square = 1,
    Sine = 2,
    Triangle = 3,
    Saw = 4,
    Noise = 5,
}

impl Wave {
    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Square,
            2 => Self::Sine,
            3 => Self::Triangle,
            4 => Self::Saw,
            5 => Self::Noise,
            _ => Self::Off,
        }
    }
}

#[derive(Clone, Copy)]
pub struct Voice {
    wave: Wave,
    phase: u32,
    phase_inc: u32,
    freq_q8: i32,
    slide_q8_per_ms: i16,
    vol_l: u8,
    vol_r: u8,
    has_dur: bool,
    rem_samples: u32,
    decay_env_fp: u32,  // 9.16 fixed-point (256 << 16 = full)
    decay_step_fp: u32, // subtracted per sample when > 0
    ms_sub: u8,
    lfsr: u16,
    noise_val: i16,
}

impl Default for Voice {
    fn default() -> Self {
        Self::new()
    }
}

impl Voice {
    pub const fn new() -> Self {
        Self {
            wave: Wave::Off,
            phase: 0,
            phase_inc: 0,
            freq_q8: 0,
            slide_q8_per_ms: 0,
            vol_l: 0,
            vol_r: 0,
            has_dur: false,
            rem_samples: 0,
            decay_env_fp: 256 << 16,
            decay_step_fp: 0,
            ms_sub: 0,
            lfsr: 0x7fff,
            noise_val: 0,
        }
    }

    pub fn stop(&mut self) {
        self.wave = Wave::Off;
    }

    #[inline]
    pub fn is_active(&self) -> bool {
        self.wave != Wave::Off
    }

    #[inline]
    fn calc_inc(freq_q8: i32) -> u32 {
        if freq_q8 > 0 {
            ((freq_q8 as u64 * PHASE_PER_Q8_FP) >> 16) as u32
        } else {
            0
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn trigger(
        &mut self,
        wave: Wave,
        freq_q8: u32,
        vol_l: u8,
        vol_r: u8,
        dur_ms: u16,
        slide_q8_per_ms: i16,
        decay_ms: u16,
    ) {
        if wave == Wave::Off || (vol_l == 0 && vol_r == 0) {
            self.wave = Wave::Off;
            return;
        }
        // Keep phase continuous when updating an already-playing voice of the same wave
        if self.wave != wave {
            self.phase = 0;
        }
        self.wave = wave;
        self.freq_q8 = freq_q8.min(i32::MAX as u32) as i32;
        self.phase_inc = Self::calc_inc(self.freq_q8);
        self.slide_q8_per_ms = slide_q8_per_ms;
        self.vol_l = vol_l;
        self.vol_r = vol_r;
        self.has_dur = dur_ms > 0;
        self.rem_samples = dur_ms as u32 * SAMPLES_PER_MS;
        let decay_total = decay_ms as u32 * SAMPLES_PER_MS;
        self.decay_env_fp = 256 << 16;
        self.decay_step_fp = (256u32 << 16)
            .checked_div(decay_total)
            .map_or(0, |s| s.max(1));
        self.ms_sub = 0;
        if self.lfsr == 0 {
            self.lfsr = 0x7fff;
        }
        if wave == Wave::Noise {
            self.noise_val = if (self.lfsr & 1) != 0 { 16383 } else { -16384 };
        }
    }

    /// Generate one stereo sample (scaled roughly to +-8192 at full volume so
    /// multiple voices mix comfortably alongside OPL2 and PCM).
    #[inline]
    pub fn sample(&mut self) -> (i32, i32) {
        if self.wave == Wave::Off {
            return (0, 0);
        }

        // 1 ms control tick (slide)
        self.ms_sub += 1;
        if self.ms_sub >= SAMPLES_PER_MS as u8 {
            self.ms_sub = 0;
            if self.slide_q8_per_ms != 0 {
                self.freq_q8 = self
                    .freq_q8
                    .saturating_add(self.slide_q8_per_ms as i32)
                    .clamp(0, 16000 << 8);
                if self.freq_q8 == 0 {
                    self.wave = Wave::Off;
                    return (0, 0);
                }
                self.phase_inc = Self::calc_inc(self.freq_q8);
            }
        }

        let inc = self.phase_inc;
        let prev = self.phase;
        self.phase = prev.wrapping_add(inc);

        // Raw oscillator in -16384..+16383
        let raw: i32 = match self.wave {
            Wave::Off => 0,
            Wave::Square => {
                if (self.phase & 0x8000_0000) == 0 {
                    16383
                } else {
                    -16384
                }
            }
            Wave::Sine => {
                let idx10 = (self.phase >> 22) as usize;
                let q = idx10 >> 8;
                let i = idx10 & 0xff;
                let v = match q {
                    0 => QSINE[i] as i32,
                    1 => QSINE[255 - i] as i32,
                    2 => -(QSINE[i] as i32),
                    _ => -(QSINE[255 - i] as i32),
                };
                v >> 1
            }
            Wave::Triangle => {
                // 0..0x7fff_ffff ramps -16384..+16383, 0x8000_0000.. ramps back down
                let p16 = (self.phase >> 16) as i32;
                if p16 < 32768 {
                    p16 - 16384
                } else {
                    49151 - p16
                }
            }
            Wave::Saw => ((self.phase >> 17) as i32) - 16384,
            Wave::Noise => {
                // Step 15-bit Galois LFSR whenever phase wraps (or every sample if freq==0)
                if inc == 0 || self.phase < prev {
                    let bit = (self.lfsr ^ (self.lfsr >> 1)) & 1;
                    self.lfsr = (self.lfsr >> 1) | (bit << 14);
                    self.noise_val = if (self.lfsr & 1) != 0 { 16383 } else { -16384 };
                }
                self.noise_val as i32
            }
        };

        // Linear decay envelope (fixed-point, zero divisions)
        let env: i32 = if self.decay_step_fp > 0 {
            let e = (self.decay_env_fp >> 16) as i32;
            self.decay_env_fp = self.decay_env_fp.saturating_sub(self.decay_step_fp);
            if self.decay_env_fp == 0 {
                self.wave = Wave::Off;
            }
            e
        } else {
            256
        };

        // Duration countdown
        if self.has_dur {
            if self.rem_samples <= 1 {
                self.wave = Wave::Off;
            } else {
                self.rem_samples -= 1;
            }
        }

        let shaped = (raw * env) >> 9; // +-8192 at full scale
        let l = (shaped * self.vol_l as i32) >> 8;
        let r = (shaped * self.vol_r as i32) >> 8;
        (l, r)
    }
}
