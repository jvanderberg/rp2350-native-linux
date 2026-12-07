//! 8-channel resampling PCM mixer at 32 kHz.
//!
//! Supports unsigned 8-bit mono (Wolfenstein 3D SoundBlaster VSWAP clips at
//! 7000 Hz), signed 16-bit LE mono, and signed 16-bit LE stereo, with linear
//! interpolation, looping, and per-channel L/R volume.

use crate::SAMPLE_HZ;

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum PcmFmt {
    U8Mono = 0,
    S16Mono = 1,
    S16Stereo = 2,
}

impl PcmFmt {
    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::S16Mono,
            2 => Self::S16Stereo,
            _ => Self::U8Mono,
        }
    }

    #[inline]
    pub fn frame_bytes(self) -> u32 {
        match self {
            Self::U8Mono => 1,
            Self::S16Mono => 2,
            Self::S16Stereo => 4,
        }
    }
}

#[derive(Clone, Copy)]
pub struct PcmChan {
    active: bool,
    addr: u32,
    frames: u32,
    fmt: PcmFmt,
    loop_play: bool,
    pos_fp: u64,  // 32.16 fixed-point frame position
    step_fp: u32, // 16.16 fixed-point step per 32 kHz output sample
    vol_l: u8,
    vol_r: u8,
}

impl Default for PcmChan {
    fn default() -> Self {
        Self::new()
    }
}

impl PcmChan {
    pub const fn new() -> Self {
        Self {
            active: false,
            addr: 0,
            frames: 0,
            fmt: PcmFmt::U8Mono,
            loop_play: false,
            pos_fp: 0,
            step_fp: 0,
            vol_l: 0,
            vol_r: 0,
        }
    }

    #[inline]
    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn stop(&mut self) {
        self.active = false;
        self.addr = 0;
        self.frames = 0;
    }

    pub fn set_vol(&mut self, vol_l: u8, vol_r: u8) {
        self.vol_l = vol_l;
        self.vol_r = vol_r;
    }

    #[allow(clippy::too_many_arguments)]
    pub fn play(
        &mut self,
        addr: u32,
        byte_len: u32,
        rate_hz: u16,
        fmt: PcmFmt,
        loop_play: bool,
        vol_l: u8,
        vol_r: u8,
    ) {
        let frames = byte_len / fmt.frame_bytes();
        if addr == 0 || frames == 0 || rate_hz == 0 || addr.checked_add(byte_len).is_none() {
            self.stop();
            return;
        }
        self.addr = addr;
        self.frames = frames;
        self.fmt = fmt;
        self.loop_play = loop_play;
        self.pos_fp = 0;
        self.step_fp = (((rate_hz as u64) << 16) / SAMPLE_HZ as u64).max(1) as u32;
        self.vol_l = vol_l;
        self.vol_r = vol_r;
        self.active = true;
    }

    /// Read frame `idx` as stereo `(left, right)` in `-32768..32767`.
    #[inline]
    fn read_frame(&self, idx: u32, read_u8: &impl Fn(u32) -> u8) -> (i32, i32) {
        match self.fmt {
            PcmFmt::U8Mono => {
                let s = (read_u8(self.addr + idx) as i32 - 128) << 8;
                (s, s)
            }
            PcmFmt::S16Mono => {
                let base = self.addr + (idx << 1);
                let lo = read_u8(base) as u16;
                let hi = read_u8(base + 1) as u16;
                let s = (lo | (hi << 8)) as i16 as i32;
                (s, s)
            }
            PcmFmt::S16Stereo => {
                let base = self.addr + (idx << 2);
                let l0 = read_u8(base) as u16;
                let l1 = read_u8(base + 1) as u16;
                let r0 = read_u8(base + 2) as u16;
                let r1 = read_u8(base + 3) as u16;
                (
                    (l0 | (l1 << 8)) as i16 as i32,
                    (r0 | (r1 << 8)) as i16 as i32,
                )
            }
        }
    }

    /// Render one interpolated stereo sample and advance playback.
    #[inline]
    pub fn sample(&mut self, read_u8: &impl Fn(u32) -> u8) -> (i32, i32) {
        if !self.active {
            return (0, 0);
        }
        let idx = (self.pos_fp >> 16) as u32;
        if idx >= self.frames {
            self.active = false;
            return (0, 0);
        }
        let frac = ((self.pos_fp >> 8) & 0xff) as i32; // 0..255
        let (l0, r0) = self.read_frame(idx, read_u8);
        let next_idx = if idx + 1 < self.frames {
            idx + 1
        } else if self.loop_play {
            0
        } else {
            idx
        };
        let (l1, r1) = if next_idx == idx {
            (l0, r0)
        } else {
            self.read_frame(next_idx, read_u8)
        };

        let l = l0 + (((l1 - l0) * frac) >> 8);
        let r = r0 + (((r1 - r0) * frac) >> 8);

        self.pos_fp += self.step_fp as u64;
        let end_fp = (self.frames as u64) << 16;
        if self.pos_fp >= end_fp {
            if self.loop_play {
                self.pos_fp %= end_fp;
            } else {
                self.active = false;
            }
        }

        // Scale down by 2 (max +-16384 per channel at full vol) for clean mixing
        let out_l = ((l >> 1) * self.vol_l as i32) >> 8;
        let out_r = ((r >> 1) * self.vol_r as i32) >> 8;
        (out_l, out_r)
    }
}
