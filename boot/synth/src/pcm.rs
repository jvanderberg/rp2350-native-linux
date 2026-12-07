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

/// Number of silent 32 kHz samples drained after stream EOF: 2 DMA half-buffers
/// (512 samples) plus 16 samples to clear PIO2's 8-word joined TX FIFO and
/// shift register so the final audio frame leaves the I2S pins before `active`
/// clears.
const STREAM_DRAIN_SAMPLES: u16 = 528;

/// Continuous 16-bit LE stereo PCM ring-buffer stream resampled to 32 kHz.
///
/// Linux writes stereo S16 LE frames into a power-of-2 ring buffer in kernel
/// PSRAM and advances `wr_frames`; core 1 reads and resamples frames here and
/// advances `rd_frames`.
#[derive(Clone, Copy)]
pub struct PcmStream {
    active: bool,
    paused: bool,
    eof: bool,
    ever_played: bool,
    addr: u32,
    cap_frames: u32,
    mask: u32,
    rd_frames: u32,
    wr_frames: u32,
    frac_fp: u32, // 0.16 fractional position within current frame
    step_fp: u32, // 16.16 source frames per 32 kHz output sample
    vol_l: u8,
    vol_r: u8,
    drain_samples: u16,
    prefill_frames: u32,
}

impl Default for PcmStream {
    fn default() -> Self {
        Self::new()
    }
}

impl PcmStream {
    pub const fn new() -> Self {
        Self {
            active: false,
            paused: false,
            eof: false,
            ever_played: false,
            addr: 0,
            cap_frames: 0,
            mask: 0,
            rd_frames: 0,
            wr_frames: 0,
            frac_fp: 0,
            step_fp: 0,
            vol_l: 0,
            vol_r: 0,
            drain_samples: 0,
            prefill_frames: 1,
        }
    }

    #[inline]
    pub fn is_active(&self) -> bool {
        self.active
    }

    #[inline]
    pub fn is_eof(&self) -> bool {
        self.eof
    }

    #[inline]
    pub fn rd_frames(&self) -> u32 {
        self.rd_frames
    }

    #[inline]
    fn avail(&self) -> u32 {
        let n = self.wr_frames.wrapping_sub(self.rd_frames);
        if n <= self.cap_frames { n } else { 0 }
    }

    #[inline]
    fn ready_to_play(&self) -> bool {
        self.ever_played || self.eof || self.avail() >= self.prefill_frames
    }

    #[inline]
    pub fn is_audible(&self) -> bool {
        self.active
            && !self.paused
            && self.ready_to_play()
            && (self.avail() > 0 || (self.eof && self.drain_samples > 0))
    }

    pub fn stop(&mut self) {
        self.active = false;
        self.paused = false;
        self.eof = false;
        self.ever_played = false;
        self.addr = 0;
        self.cap_frames = 0;
        self.mask = 0;
        self.rd_frames = 0;
        self.wr_frames = 0;
        self.frac_fp = 0;
        self.step_fp = 0;
        self.drain_samples = 0;
        self.prefill_frames = 1;
    }

    pub fn start(&mut self, addr: u32, cap_frames: u32, rate_hz: u16, vol_l: u8, vol_r: u8) {
        let Some(byte_len) = cap_frames.checked_mul(4) else {
            self.stop();
            return;
        };
        if addr == 0
            || !(2..=65536).contains(&cap_frames)
            || !cap_frames.is_power_of_two()
            || rate_hz == 0
            || addr.checked_add(byte_len).is_none()
        {
            self.stop();
            return;
        }
        self.addr = addr;
        self.cap_frames = cap_frames;
        self.mask = cap_frames - 1;
        self.rd_frames = 0;
        self.wr_frames = 0;
        self.frac_fp = 0;
        self.step_fp = (((rate_hz as u64) << 16) / SAMPLE_HZ as u64).max(1) as u32;
        self.vol_l = vol_l;
        self.vol_r = vol_r;
        self.paused = false;
        self.eof = false;
        self.ever_played = false;
        self.drain_samples = 0;
        // Wait until at least 2 DMA halves (512 output frames at 32 kHz) of
        // source audio are buffered before waking DMA, so startup never
        // underruns on a small initial write (EOF bypasses this for short clips).
        let startup_frames = (512u64 * rate_hz as u64).div_ceil(SAMPLE_HZ as u64) as u32;
        self.prefill_frames = startup_frames.min(cap_frames).max(1);
        self.active = true;
    }

    pub fn set_wr(&mut self, wr_frames: u32) {
        if self.active && !self.eof {
            self.wr_frames = wr_frames;
        }
    }

    pub fn set_paused(&mut self, paused: bool) {
        if self.active {
            self.paused = paused;
        }
    }

    pub fn set_vol(&mut self, vol_l: u8, vol_r: u8) {
        self.vol_l = vol_l;
        self.vol_r = vol_r;
    }

    /// Latch EOF along with the producer's final write counter so frames
    /// published right before the EOF command are never missed.
    pub fn set_eof(&mut self, final_wr: u32) {
        if !self.active || self.eof {
            return;
        }
        self.wr_frames = final_wr;
        self.eof = true;
        if self.avail() == 0 && (!self.ever_played || self.drain_samples == 0) {
            self.active = false;
        }
    }

    #[inline]
    fn read_frame(&self, idx: u32, read_u8: &impl Fn(u32) -> u8) -> (i32, i32) {
        let base = self.addr + ((idx & self.mask) << 2);
        let l0 = read_u8(base) as u16;
        let l1 = read_u8(base + 1) as u16;
        let r0 = read_u8(base + 2) as u16;
        let r1 = read_u8(base + 3) as u16;
        (
            (l0 | (l1 << 8)) as i16 as i32,
            (r0 | (r1 << 8)) as i16 as i32,
        )
    }

    /// Render one interpolated stereo sample from the ring and advance `rd_frames`.
    /// Never inlined into `Synth::render` so it stays in flash instead of
    /// growing `.core1_text` in SRAM.
    #[inline(never)]
    pub fn sample(&mut self, read_u8: &impl Fn(u32) -> u8) -> (i32, i32) {
        if !self.active || self.paused || !self.ready_to_play() {
            return (0, 0);
        }
        let avail = self.avail();
        if avail == 0 {
            if self.eof {
                if !self.ever_played || self.drain_samples <= 1 {
                    self.drain_samples = 0;
                    self.active = false;
                } else {
                    self.drain_samples -= 1;
                }
            }
            return (0, 0);
        }

        self.ever_played = true;
        self.drain_samples = STREAM_DRAIN_SAMPLES;

        let (l0, r0) = self.read_frame(self.rd_frames, read_u8);
        let frac = ((self.frac_fp >> 8) & 0xff) as i32;
        let (l, r) = if self.step_fp > 0x10000 && avail >= 2 {
            // Downsampling (> 32 kHz): 2-tap box pre-filter before linear
            // interpolation puts a spectral null at input Nyquist (e.g. 24 kHz
            // in 48 kHz audio) to suppress folding into the audible band.
            let (l1, r1) = self.read_frame(self.rd_frames.wrapping_add(1), read_u8);
            let ml0 = (l0 + l1) >> 1;
            let mr0 = (r0 + r1) >> 1;
            if avail >= 3 && frac != 0 {
                let (l2, r2) = self.read_frame(self.rd_frames.wrapping_add(2), read_u8);
                let ml1 = (l1 + l2) >> 1;
                let mr1 = (r1 + r2) >> 1;
                (
                    ml0 + (((ml1 - ml0) * frac) >> 8),
                    mr0 + (((mr1 - mr0) * frac) >> 8),
                )
            } else {
                (ml0, mr0)
            }
        } else if avail >= 2 && frac != 0 {
            let (l1, r1) = self.read_frame(self.rd_frames.wrapping_add(1), read_u8);
            (
                l0 + (((l1 - l0) * frac) >> 8),
                r0 + (((r1 - r0) * frac) >> 8),
            )
        } else {
            (l0, r0)
        };

        let next_fp = self.frac_fp + self.step_fp;
        let adv = next_fp >> 16;
        if adv <= avail {
            self.rd_frames = self.rd_frames.wrapping_add(adv);
            self.frac_fp = next_fp & 0xffff;
        } else {
            self.rd_frames = self.rd_frames.wrapping_add(avail);
            self.frac_fp = 0;
        }

        let out_l = ((l >> 1) * self.vol_l as i32) >> 8;
        let out_r = ((r >> 1) * self.vol_r as i32) >> 8;
        (out_l, out_r)
    }
}
