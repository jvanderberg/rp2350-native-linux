//! Core-1 audio engine for RP2350 native Linux (`no_std`, zero dependencies).
//!
//! Combines three engines into one 32 kHz 16-bit stereo I2S stream:
//! - 9-channel YM3812 (OPL2) FM synthesizer + 700 Hz IMF music & 140 Hz AdLib SFX sequencers
//! - 8 waveform/tone voices (square, sine, triangle, sawtooth, LFSR noise) + 140 Hz PC Speaker sequencer
//! - 8-channel resampling PCM sample mixer (U8 mono, S16 mono/stereo)

#![no_std]

pub mod opl2;
pub mod pcm;
mod tables;
pub mod voices;

use opl2::Opl2;
use pcm::{PcmChan, PcmFmt, PcmStream};
use voices::{Voice, Wave};

/// Output sample rate (Hz): exact PIO clock divisor at every RP2350 CPU preset.
pub const SAMPLE_HZ: u32 = 32_000;
/// Number of waveform/tone voices.
pub const NUM_VOICES: usize = 8;
/// Number of PCM mixer channels.
pub const NUM_PCM: usize = 8;

/// Command opcodes shared with `boot/src/io.rs` and `linux/drivers/rp2350/rp2350-io.h`.
pub const CMD_RESET: u8 = 0;
pub const CMD_VOICE: u8 = 1;
pub const CMD_OPL_WRITE: u8 = 2;
pub const CMD_OPL_MUSIC: u8 = 3;
pub const CMD_OPL_SFX: u8 = 4;
pub const CMD_PCSPK_SEQ: u8 = 5;
pub const CMD_PCM_PLAY: u8 = 6;
pub const CMD_PCM_CTL: u8 = 7;
pub const CMD_PCM_STREAM: u8 = 8;

/// Wolf3D AdLib SFX channel 0 register map for the 11 instrument bytes.
const ADLIB_SFX_REGS: [u8; 11] = [
    0x20, 0x23, 0x40, 0x43, 0x60, 0x63, 0x80, 0x83, 0xe0, 0xe3, 0xc0,
];

/// IMF music sequencer (default 700 Hz, loops cleanly on EOF).
struct ImfSeq {
    active: bool,
    addr: u32,
    len: u32,
    pos: u32,
    rate_hz: u32,
    tick_acc: u32,
    delay_ticks: u32,
    base_vol: u8,
    fade_vol_fp: u32,  // 8.16 fixed-point current volume during fade
    fade_step_fp: u32, // subtracted per sample when > 0
}

impl ImfSeq {
    const fn new() -> Self {
        Self {
            active: false,
            addr: 0,
            len: 0,
            pos: 0,
            rate_hz: 700,
            tick_acc: 0,
            delay_ticks: 0,
            base_vol: 255,
            fade_vol_fp: 0,
            fade_step_fp: 0,
        }
    }

    fn stop(&mut self, opl: &mut Opl2) {
        self.active = false;
        self.addr = 0;
        self.len = 0;
        self.pos = 0;
        self.fade_vol_fp = 0;
        self.fade_step_fp = 0;
        opl.silence_music();
    }

    fn start(&mut self, opl: &mut Opl2, addr: u32, len: u32, start_off: u32, rate_hz: u16) {
        opl.silence_music();
        // Reset global waveform select enable (Wolf3D IMF songs expect it on)
        opl.write(0x01, 0x20);
        let quad_len = len & !3;
        if addr == 0 || quad_len < 4 || addr.checked_add(quad_len).is_none() {
            self.active = false;
            return;
        }
        self.addr = addr;
        self.len = quad_len;
        let off = start_off & !3;
        self.pos = if off < quad_len { off } else { 0 };
        self.rate_hz = if rate_hz == 0 { 700 } else { rate_hz as u32 };
        self.tick_acc = SAMPLE_HZ; // fire immediately on first sample
        self.delay_ticks = 0;
        self.fade_vol_fp = 0;
        self.fade_step_fp = 0;
        opl.music_vol = self.base_vol;
        self.active = true;
    }

    fn fade_out(&mut self, opl: &Opl2, ms: u32) {
        if !self.active {
            return;
        }
        let samples = ms.saturating_mul(SAMPLE_HZ / 1000).max(1);
        self.fade_vol_fp = (opl.music_vol as u32) << 16;
        self.fade_step_fp = (self.fade_vol_fp / samples).max(1);
    }

    fn set_vol(&mut self, opl: &mut Opl2, vol: u8) {
        self.base_vol = vol;
        if self.fade_step_fp == 0 {
            opl.music_vol = vol;
        }
    }

    #[inline]
    fn step(&mut self, opl: &mut Opl2, read_u8: &impl Fn(u32) -> u8) {
        if !self.active {
            return;
        }
        if self.fade_step_fp > 0 {
            if self.fade_vol_fp <= self.fade_step_fp {
                self.stop(opl);
                return;
            }
            self.fade_vol_fp -= self.fade_step_fp;
            opl.music_vol = (self.fade_vol_fp >> 16) as u8;
        }

        self.tick_acc += self.rate_hz;
        if self.tick_acc >= SAMPLE_HZ {
            self.tick(opl, read_u8);
        }
    }

    #[inline(never)]
    fn tick(&mut self, opl: &mut Opl2, read_u8: &impl Fn(u32) -> u8) {
        while self.tick_acc >= SAMPLE_HZ {
            self.tick_acc -= SAMPLE_HZ;
            if self.delay_ticks > 0 {
                self.delay_ticks -= 1;
                if self.delay_ticks > 0 {
                    continue;
                }
            }
            // Drain all zero-delay register writes at this tick (bound loop to prevent spin)
            let mut guard = 0u32;
            while self.delay_ticks == 0 && guard < 64 {
                guard += 1;
                if self.pos + 4 > self.len {
                    self.pos = 0;
                }
                let p = self.addr + self.pos;
                let reg = read_u8(p);
                let val = read_u8(p + 1);
                let d_lo = read_u8(p + 2) as u32;
                let d_hi = read_u8(p + 3) as u32;
                self.pos += 4;
                if self.pos >= self.len {
                    self.pos = 0;
                }
                // Protect channel 0 (SFX) from IMF music writes? Wolf3D IMF music
                // only uses channels 1..8, so passing straight through is safe.
                opl.write(reg, val);
                self.delay_ticks = d_lo | (d_hi << 8);
            }
        }
    }
}

/// 140 Hz Wolf3D AdLib SFX sequencer on OPL2 channel 0.
struct AdlibSfxSeq {
    active: bool,
    addr: u32,
    len: u32,
    pos: u32,
    block: u8,
    tick_acc: u32,
}

impl AdlibSfxSeq {
    const fn new() -> Self {
        Self {
            active: false,
            addr: 0,
            len: 0,
            pos: 0,
            block: 0,
            tick_acc: 0,
        }
    }

    fn stop(&mut self, opl: &mut Opl2) {
        self.active = false;
        self.addr = 0;
        self.len = 0;
        self.pos = 0;
        opl.write(0xb0, self.block & !0x20);
    }

    fn start(
        &mut self,
        opl: &mut Opl2,
        addr: u32,
        data_len: u32,
        vol_l: u8,
        vol_r: u8,
        read_u8: &impl Fn(u32) -> u8,
    ) {
        let Some(data_addr) = addr
            .checked_add(12)
            .filter(|a| a.checked_add(data_len).is_some())
        else {
            self.stop(opl);
            return;
        };
        if addr == 0 || data_len == 0 {
            self.stop(opl);
            return;
        }
        // Buffer layout: 11 instrument bytes + 1 block byte + `data_len` pitch bytes
        opl.silence_sfx();
        opl.write(0x01, 0x20);
        for (i, &reg) in ADLIB_SFX_REGS.iter().enumerate() {
            let val = read_u8(addr + i as u32);
            opl.write(reg, val);
        }
        let raw_block = read_u8(addr + 11);
        self.block = ((raw_block & 7) << 2) | 0x20;
        self.addr = data_addr;
        self.len = data_len;
        self.pos = 0;
        self.tick_acc = SAMPLE_HZ; // trigger first byte immediately
        opl.sfx_vol_l = vol_l;
        opl.sfx_vol_r = vol_r;
        self.active = true;
    }

    #[inline]
    fn step(&mut self, opl: &mut Opl2, read_u8: &impl Fn(u32) -> u8) {
        if !self.active {
            return;
        }
        self.tick_acc += 140;
        if self.tick_acc >= SAMPLE_HZ {
            self.tick(opl, read_u8);
        }
    }

    #[inline(never)]
    fn tick(&mut self, opl: &mut Opl2, read_u8: &impl Fn(u32) -> u8) {
        self.tick_acc -= SAMPLE_HZ;
        if self.pos >= self.len {
            self.stop(opl);
            return;
        }
        let b = read_u8(self.addr + self.pos);
        self.pos += 1;
        if b == 0 {
            opl.write(0xb0, self.block & !0x20);
        } else {
            opl.write(0xa0, b);
            opl.write(0xb0, self.block);
        }
    }
}

/// 140 Hz Wolf3D PC Speaker sequencer (uses a dedicated internal square voice).
struct PcSpkSeq {
    active: bool,
    addr: u32,
    len: u32,
    pos: u32,
    vol: u8,
    tick_acc: u32,
    voice: Voice,
}

impl PcSpkSeq {
    const fn new() -> Self {
        Self {
            active: false,
            addr: 0,
            len: 0,
            pos: 0,
            vol: 128,
            tick_acc: 0,
            voice: Voice::new(),
        }
    }

    fn stop(&mut self) {
        self.active = false;
        self.addr = 0;
        self.len = 0;
        self.pos = 0;
        self.voice.stop();
    }

    fn start(&mut self, addr: u32, len: u32, vol: u8) {
        if addr == 0 || len == 0 || addr.checked_add(len).is_none() {
            self.stop();
            return;
        }
        self.addr = addr;
        self.len = len;
        self.pos = 0;
        self.vol = vol;
        self.tick_acc = SAMPLE_HZ;
        self.active = true;
    }

    #[inline]
    fn sample(&mut self, read_u8: &impl Fn(u32) -> u8) -> (i32, i32) {
        if !self.active {
            return (0, 0);
        }
        self.tick_acc += 140;
        if self.tick_acc >= SAMPLE_HZ {
            self.tick_acc -= SAMPLE_HZ;
            if self.pos >= self.len {
                self.stop();
                return (0, 0);
            }
            let b = read_u8(self.addr + self.pos);
            self.pos += 1;
            if b == 0 {
                self.voice.stop();
            } else {
                // Original DOS PC Speaker: divider = b * 60; freq = 1193181 / divider
                let freq_q8 = (1_193_181u32 * 256) / (b as u32 * 60);
                self.voice
                    .trigger(Wave::Square, freq_q8, self.vol, self.vol, 0, 0, 0);
            }
        }
        self.voice.sample()
    }
}

/// Top-level core-1 synthesizer + mixer.
pub struct Synth {
    pub opl: Opl2,
    pub voices: [Voice; NUM_VOICES],
    pub pcm: [PcmChan; NUM_PCM],
    pub stream: PcmStream,
    imf: ImfSeq,
    adlib_sfx: AdlibSfxSeq,
    pcspk: PcSpkSeq,
    pub master_vol: u8,
    // 1-pole DC-blocking high-pass filter state (~20 Hz at 32 kHz, y in Q8)
    dc_x_l: i32,
    dc_x_r: i32,
    dc_y_l: i32,
    dc_y_r: i32,
}

impl Default for Synth {
    fn default() -> Self {
        Self::new()
    }
}

impl Synth {
    pub const fn new() -> Self {
        Self {
            opl: Opl2::new(),
            voices: [Voice::new(); NUM_VOICES],
            pcm: [PcmChan::new(); NUM_PCM],
            stream: PcmStream::new(),
            imf: ImfSeq::new(),
            adlib_sfx: AdlibSfxSeq::new(),
            pcspk: PcSpkSeq::new(),
            master_vol: 128, // 50% default: clear & balanced with full 0..255 headroom
            dc_x_l: 0,
            dc_x_r: 0,
            dc_y_l: 0,
            dc_y_r: 0,
        }
    }

    pub fn reset(&mut self) {
        self.imf = ImfSeq::new();
        self.adlib_sfx = AdlibSfxSeq::new();
        self.pcspk.stop();
        self.opl.reset();
        for v in &mut self.voices {
            v.stop();
        }
        for p in &mut self.pcm {
            p.stop();
        }
        self.stream.stop();
        self.dc_x_l = 0;
        self.dc_x_r = 0;
        self.dc_y_l = 0;
        self.dc_y_r = 0;
    }

    /// True if any synth source is active or the DC blocker is still decaying
    /// to zero. Used by core 1 to pause I2S into MAX98357A standby.
    /// Note: stays true while sources are active even when `master_vol == 0`
    /// so finite sounds/sequencers advance and clear `active_mask()`.
    pub fn is_audible(&self) -> bool {
        self.voices.iter().any(|v| v.is_active())
            || self.pcm.iter().any(|p| p.is_active())
            || self.stream.is_audible()
            || self.opl.is_active()
            || self.imf.active
            || self.adlib_sfx.active
            || self.pcspk.active
            || self.dc_y_l.abs() > 255
            || self.dc_y_r.abs() > 255
    }

    /// Active status bitmask exposed to Linux via `SND_ACTIVE`:
    /// - bits 0..7: active PCM channels
    /// - bit 8: OPL2 IMF music playing
    /// - bit 9: OPL2 AdLib SFX playing
    /// - bit 10: PC Speaker sequence playing
    /// - bit 11: continuous PCM stream active
    /// - bits 16..23: active tone voices
    pub fn active_mask(&self) -> u32 {
        let mut m = 0u32;
        for (i, p) in self.pcm.iter().enumerate() {
            if p.is_active() {
                m |= 1 << i;
            }
        }
        if self.imf.active {
            m |= 1 << 8;
        }
        if self.adlib_sfx.active {
            m |= 1 << 9;
        }
        if self.pcspk.active {
            m |= 1 << 10;
        }
        if self.stream.is_active() {
            m |= 1 << 11;
        }
        for (i, v) in self.voices.iter().enumerate() {
            if v.is_active() {
                m |= 1 << (16 + i);
            }
        }
        m
    }

    /// Current stream read frame counter (published to `SND_STREAM_RD`).
    pub fn stream_rd(&self) -> u32 {
        self.stream.rd_frames()
    }

    /// Update the stream write frame counter from `SND_STREAM_WR`.
    pub fn set_stream_wr(&mut self, wr_frames: u32) {
        self.stream.set_wr(wr_frames);
    }

    /// Current IMF music byte offset (for Wolf3D `SD_MusicOff` / `SD_ContinueMusic`).
    pub fn music_pos(&self) -> u32 {
        self.imf.pos
    }

    /// Execute one 4-word command from the shared ring.
    pub fn exec(&mut self, w0: u32, w1: u32, w2: u32, w3: u32, read_u8: &impl Fn(u32) -> u8) {
        let op = (w0 & 0xff) as u8;
        match op {
            CMD_RESET => self.reset(),
            CMD_VOICE => {
                let ch = ((w0 >> 8) & 0xff) as usize;
                let wave = Wave::from_u8(((w0 >> 16) & 0xff) as u8);
                if ch < NUM_VOICES {
                    let vol_l = (w2 & 0xff) as u8;
                    let vol_r = ((w2 >> 8) & 0xff) as u8;
                    let dur_ms = (w2 >> 16) as u16;
                    let slide = (w3 & 0xffff) as i16;
                    let decay = (w3 >> 16) as u16;
                    self.voices[ch].trigger(wave, w1, vol_l, vol_r, dur_ms, slide, decay);
                }
            }
            CMD_OPL_WRITE => {
                let count = ((w0 >> 8) & 0xff).min(4);
                let pairs = [
                    (((w0 >> 16) & 0xff) as u8, ((w0 >> 24) & 0xff) as u8),
                    ((w1 & 0xff) as u8, ((w1 >> 8) & 0xff) as u8),
                    (((w1 >> 16) & 0xff) as u8, ((w1 >> 24) & 0xff) as u8),
                    ((w2 & 0xff) as u8, ((w2 >> 8) & 0xff) as u8),
                ];
                for &(reg, val) in &pairs[..count as usize] {
                    self.opl.write(reg, val);
                }
            }
            CMD_OPL_MUSIC => {
                let sub = ((w0 >> 8) & 0xff) as u8;
                match sub {
                    0 => self.imf.stop(&mut self.opl),
                    1 => {
                        let start_off = w3 & 0xffff;
                        let rate_hz = (w3 >> 16) as u16;
                        self.imf.start(&mut self.opl, w1, w2, start_off, rate_hz);
                    }
                    2 => self.imf.fade_out(&self.opl, w1),
                    3 => self.imf.set_vol(&mut self.opl, (w1 & 0xff) as u8),
                    _ => {}
                }
            }
            CMD_OPL_SFX => {
                let sub = ((w0 >> 8) & 0xff) as u8;
                match sub {
                    0 => self.adlib_sfx.stop(&mut self.opl),
                    1 => {
                        let vol_l = (w3 & 0xff) as u8;
                        let vol_r = ((w3 >> 8) & 0xff) as u8;
                        self.adlib_sfx
                            .start(&mut self.opl, w1, w2, vol_l, vol_r, read_u8);
                    }
                    _ => {}
                }
            }
            CMD_PCSPK_SEQ => {
                let sub = ((w0 >> 8) & 0xff) as u8;
                match sub {
                    0 => self.pcspk.stop(),
                    1 => self.pcspk.start(w1, w2, (w3 & 0xff) as u8),
                    _ => {}
                }
            }
            CMD_PCM_PLAY => {
                let ch = ((w0 >> 8) & 0xff) as usize;
                let fmt = PcmFmt::from_u8(((w0 >> 16) & 0xff) as u8);
                let loop_play = ((w0 >> 24) & 1) != 0;
                if ch < NUM_PCM {
                    let rate_hz = (w3 & 0xffff) as u16;
                    let vol_l = ((w3 >> 16) & 0xff) as u8;
                    let vol_r = ((w3 >> 24) & 0xff) as u8;
                    self.pcm[ch].play(w1, w2, rate_hz, fmt, loop_play, vol_l, vol_r);
                }
            }
            CMD_PCM_CTL => {
                let ch = ((w0 >> 8) & 0xff) as usize;
                let sub = ((w0 >> 16) & 0xff) as u8;
                match sub {
                    0 => {
                        if ch == 0xff {
                            for p in &mut self.pcm {
                                p.stop();
                            }
                        } else if ch < NUM_PCM {
                            self.pcm[ch].stop();
                        }
                    }
                    1 if ch < NUM_PCM => {
                        self.pcm[ch].set_vol((w1 & 0xff) as u8, ((w1 >> 8) & 0xff) as u8);
                    }
                    _ => {}
                }
            }
            CMD_PCM_STREAM => {
                let sub = ((w0 >> 8) & 0xff) as u8;
                match sub {
                    0 => self.stream.stop(),
                    1 => {
                        let rate_hz = (w3 & 0xffff) as u16;
                        let vol_l = ((w3 >> 16) & 0xff) as u8;
                        let vol_r = ((w3 >> 24) & 0xff) as u8;
                        self.stream.start(w1, w2, rate_hz, vol_l, vol_r);
                    }
                    2 => self.stream.set_paused(true),
                    3 => self.stream.set_paused(false),
                    4 => self
                        .stream
                        .set_vol((w1 & 0xff) as u8, ((w1 >> 8) & 0xff) as u8),
                    5 => self.stream.set_eof(w1),
                    _ => {}
                }
            }
            _ => {}
        }
    }

    /// Render `out.len()` stereo 16-bit I2S words (`(left << 16) | right`).
    pub fn render(&mut self, out: &mut [u32], read_u8: &impl Fn(u32) -> u8) {
        let any_voice = self.voices.iter().any(|v| v.is_active());
        let any_pcm = self.pcm.iter().any(|p| p.is_active());
        let any_stream = self.stream.is_audible();
        let any_opl = self.opl.is_active() || self.imf.active || self.adlib_sfx.active;
        let any_pcspk = self.pcspk.active;
        let dc_tail = self.dc_y_l.abs() > 255 || self.dc_y_r.abs() > 255;

        if !any_voice && !any_pcm && !any_stream && !any_opl && !any_pcspk && !dc_tail {
            self.dc_x_l = 0;
            self.dc_x_r = 0;
            self.dc_y_l = 0;
            self.dc_y_r = 0;
            out.fill(0);
            return;
        }

        let master = self.master_vol as i32;
        for slot in out.iter_mut() {
            let mut l = 0i32;
            let mut r = 0i32;

            if any_opl {
                self.imf.step(&mut self.opl, read_u8);
                self.adlib_sfx.step(&mut self.opl, read_u8);
                let (ol, or) = self.opl.sample();
                l += ol << 1;
                r += or << 1;
            }
            if any_voice {
                for v in &mut self.voices {
                    if v.is_active() {
                        let (vl, vr) = v.sample();
                        l += vl;
                        r += vr;
                    }
                }
            }
            if any_pcspk {
                let (pl, pr) = self.pcspk.sample(read_u8);
                l += pl;
                r += pr;
            }
            if any_pcm {
                for p in &mut self.pcm {
                    if p.is_active() {
                        let (sl, sr) = p.sample(read_u8);
                        l += sl;
                        r += sr;
                    }
                }
            }
            if any_stream {
                let (sl, sr) = self.stream.sample(read_u8);
                l += sl;
                r += sr;
            }

            // 1-pole DC-blocking HPF (~20 Hz at 32 kHz): y[n] = x[n] - x[n-1] + (255/256)*y[n-1]
            // Removes DC from unipolar OPL2 waveforms (ws 1..3) and asymmetric PCM so a
            // DC-coupled Class-D amp (MAX98357A) never pushes DC heat into the speaker coil.
            let yl = ((l - self.dc_x_l) << 8) + self.dc_y_l - (self.dc_y_l >> 8);
            let yr = ((r - self.dc_x_r) << 8) + self.dc_y_r - (self.dc_y_r >> 8);
            self.dc_x_l = l;
            self.dc_x_r = r;
            self.dc_y_l = yl;
            self.dc_y_r = yr;

            let ls = (((yl >> 8) * master) >> 8).clamp(i16::MIN as i32, i16::MAX as i32) as i16;
            let rs = (((yr >> 8) * master) >> 8).clamp(i16::MIN as i32, i16::MAX as i32) as i16;
            *slot = ((ls as u16 as u32) << 16) | (rs as u16 as u32);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zero_mem(_addr: u32) -> u8 {
        0
    }

    fn unpack(w: u32) -> (i16, i16) {
        ((w >> 16) as i16, (w & 0xffff) as i16)
    }

    #[test]
    fn idle_renders_silence() {
        let mut s = Synth::new();
        let mut buf = [0xdead_beefu32; 64];
        s.render(&mut buf, &zero_mem);
        assert!(buf.iter().all(|&w| w == 0));
        assert_eq!(s.active_mask(), 0);
        assert!(!s.is_audible());
    }

    #[test]
    fn tone_voice_frequency_and_duration() {
        let mut s = Synth::new();
        s.master_vol = 255;
        // 1000 Hz sine on voice 0 for 10 ms (320 samples)
        s.exec(
            CMD_VOICE as u32 | (Wave::Sine as u32) << 16,
            1000 << 8,
            255 | (128 << 8) | (10 << 16),
            0,
            &zero_mem,
        );
        assert_ne!(s.active_mask() & (1 << 16), 0);

        let mut buf = [0u32; 320];
        s.render(&mut buf, &zero_mem);
        // Should complete right at 320 samples
        assert_eq!(s.active_mask() & (1 << 16), 0);

        // Count rising zero-crossings on left channel: 10 ms of 1000 Hz = 10 cycles
        let mut crossings = 0;
        let mut max_l = 0i16;
        let mut max_r = 0i16;
        for w in buf.windows(2) {
            let (l0, r0) = unpack(w[0]);
            let (l1, _) = unpack(w[1]);
            if l0 <= 0 && l1 > 0 {
                crossings += 1;
            }
            max_l = max_l.max(l0.abs());
            max_r = max_r.max(r0.abs());
        }
        assert!((9..=11).contains(&crossings), "crossings={crossings}");
        assert!(max_l > 7000 && max_r > 3500 && max_r < 4500);
    }

    #[test]
    fn opl2_a440_tone_and_key_off() {
        let mut s = Synth::new();
        s.master_vol = 255;
        // Simple additive/FM carrier on channel 1 (mod slot 1, car slot 4 -> regs +1, +4)
        s.opl.write(0x01, 0x20); // WSE
        s.opl.write(0x24, 0x21); // car ch1: sustain=1, mult=1
        s.opl.write(0x44, 0x00); // car ch1: TL=0 (max vol)
        s.opl.write(0x64, 0xf0); // car ch1: fast attack (15), decay 0
        s.opl.write(0x84, 0x0f); // car ch1: sustain level 0, fast release (15)
        s.opl.write(0xc1, 0x00); // ch1: FM (mod silent -> pure sine carrier)
        // A440: block 4, fnum 580 (0x244)
        s.opl.write(0xa1, 0x44);
        s.opl.write(0xb1, 0x20 | (4 << 2) | 0x02);

        let mut buf = [0u32; 3200]; // 100 ms -> ~44 cycles
        s.render(&mut buf, &zero_mem);
        let mut crossings = 0;
        let mut peak = 0i16;
        for w in buf.windows(2) {
            let (l0, _) = unpack(w[0]);
            let (l1, _) = unpack(w[1]);
            if l0 <= 0 && l1 > 0 {
                crossings += 1;
            }
            peak = peak.max(l0.abs());
        }
        assert!((43..=45).contains(&crossings), "crossings={crossings}");
        assert!(peak > 2000, "peak={peak}");

        // Key-off -> fast release decays to silence
        s.opl.write(0xb1, (4 << 2) | 0x02);
        let mut tail = [0u32; 3200];
        s.render(&mut tail, &zero_mem);
        assert_eq!(unpack(tail[3199]).0, 0);
        assert!(!s.opl.is_active());
    }

    #[test]
    fn opl2_finite_attack_rate_ramps_and_releases() {
        let mut s = Synth::new();
        s.master_vol = 255;
        // AR = 8 (non-instant exponential attack), DR = 6, SL = 4, RR = 12
        s.opl.write(0x01, 0x20);
        s.opl.write(0x24, 0x21); // sustain=1, mult=1
        s.opl.write(0x44, 0x00); // TL=0
        s.opl.write(0x64, 0x86); // AR=8, DR=6
        s.opl.write(0x84, 0x4c); // SL=4, RR=12
        s.opl.write(0xc1, 0x00);
        s.opl.write(0xa1, 0x44);
        s.opl.write(0xb1, 0x20 | (4 << 2) | 0x02);

        let mut early = [0u32; 320]; // first 10 ms (still attacking)
        let mut mid = [0u32; 3200]; // next 100 ms (reaches peak and decays to sustain)
        s.render(&mut early, &zero_mem);
        s.render(&mut mid, &zero_mem);
        let peak_early = early.iter().map(|&w| unpack(w).0.abs()).max().unwrap_or(0);
        let peak_mid = mid.iter().map(|&w| unpack(w).0.abs()).max().unwrap_or(0);
        assert!(peak_mid > 2000, "peak_mid={peak_mid}");
        assert!(
            peak_mid > peak_early,
            "expected attack ramp: early={peak_early} mid={peak_mid}"
        );

        // Key-off -> decays cleanly to Off
        s.opl.write(0xb1, (4 << 2) | 0x02);
        let mut rel = [0u32; 6400];
        s.render(&mut rel, &zero_mem);
        assert!(!s.opl.is_active());
    }

    #[test]
    fn dc_blocker_removes_unipolar_opl2_offset() {
        let mut s = Synth::new();
        s.master_vol = 255;
        // OPL2 abs-sine waveform (ws=2): strictly >= 0 raw, large positive DC offset
        s.opl.write(0x01, 0x20);
        s.opl.write(0x24, 0x21);
        s.opl.write(0x44, 0x00);
        s.opl.write(0x64, 0xf0);
        s.opl.write(0x84, 0x0f);
        s.opl.write(0xe4, 0x02); // ws = 2 (abs-sine)
        s.opl.write(0xc1, 0x00);
        s.opl.write(0xa1, 0x44);
        s.opl.write(0xb1, 0x20 | (4 << 2) | 0x02);

        // Let DC blocker settle (100 ms), then measure mean over next 100 ms
        let mut settle = [0u32; 3200];
        let mut meas = [0u32; 3200];
        s.render(&mut settle, &zero_mem);
        s.render(&mut meas, &zero_mem);
        let sum: i64 = meas.iter().map(|&w| unpack(w).0 as i64).sum();
        let mean = sum / meas.len() as i64;
        assert!(mean.abs() < 30, "expected near-zero DC mean, got {mean}");
    }

    #[test]
    fn imf_music_sequencer_loops_and_fades() {
        let mut s = Synth::new();
        s.master_vol = 255;
        // Tiny IMF stream: configure ch1 carrier + key-on, wait 10 ticks (at 700 Hz)
        let imf: [u8; 28] = [
            0x24, 0x21, 0, 0, // car ch1 sustain, mult=1
            0x44, 0x00, 0, 0, // TL=0
            0x64, 0xf0, 0, 0, // AR=15
            0x84, 0x0f, 0, 0, // SL=0, RR=15
            0xc1, 0x00, 0, 0, // FM
            0xa1, 0x44, 0, 0, // fnum lo
            0xb1, 0x32, 10, 0, // key-on + 10 tick delay
        ];
        let base = 0x1140_1000u32;
        let reader = |addr: u32| -> u8 {
            let off = (addr - base) as usize;
            imf.get(off).copied().unwrap_or(0)
        };
        s.exec(
            CMD_OPL_MUSIC as u32 | (1 << 8),
            base,
            imf.len() as u32,
            700 << 16,
            &reader,
        );
        assert_ne!(s.active_mask() & (1 << 8), 0);

        let mut buf = [0u32; 1024];
        s.render(&mut buf, &reader);
        assert!(buf.iter().any(|&w| w != 0));

        // Fade out over 20 ms (640 samples)
        s.exec(CMD_OPL_MUSIC as u32 | (2 << 8), 20, 0, 0, &reader);
        s.render(&mut buf, &reader);
        assert_eq!(s.active_mask() & (1 << 8), 0);
    }

    #[test]
    fn pcm_u8_resampling_and_panning() {
        let mut s = Synth::new();
        s.master_vol = 255;
        // 7000 Hz U8 clip with constant +127 (0xff) for 70 samples (10 ms = 320 output samples)
        let clip = [255u8; 70];
        let base = 0x1140_2000u32;
        let reader = |addr: u32| -> u8 {
            let off = (addr - base) as usize;
            clip.get(off).copied().unwrap_or(128)
        };
        s.exec(
            CMD_PCM_PLAY as u32 | (2 << 8), // ch 2, U8 mono, no loop
            base,
            clip.len() as u32,
            7000 | (255 << 16) | (64 << 24),
            &reader,
        );
        assert_ne!(s.active_mask() & (1 << 2), 0);

        let mut buf = [0u32; 400];
        s.render(&mut buf, &reader);
        // Sample 10 is near the start of the step (before 20 Hz HPF decays it)
        let (l_early, r_early) = unpack(buf[10]);
        assert!(l_early > 14000, "l_early={l_early}");
        assert!(r_early > 3000 && r_early < 5000, "r_early={r_early}");
        assert_eq!(s.active_mask() & (1 << 2), 0);
    }

    #[test]
    fn adlib_sfx_and_pcspk_sequences() {
        let mut s = Synth::new();
        s.master_vol = 255;
        // AdLib SFX: 11 inst bytes + block + 4 pitch bytes
        let mut sfx = [0u8; 16];
        sfx[1] = 0x21; // cChar
        sfx[3] = 0x00; // cScale
        sfx[5] = 0xf0; // cAttack
        sfx[7] = 0x0f; // cSus
        sfx[10] = 0x00; // nConn (0 = FM)
        sfx[11] = 4; // block 4
        sfx[12..16].copy_from_slice(&[0x44, 0x44, 0x50, 0x00]);
        let base = 0x1140_3000u32;
        let reader = |addr: u32| -> u8 { sfx[(addr - base) as usize] };
        s.exec(
            CMD_OPL_SFX as u32 | (1 << 8),
            base,
            4,
            255 | (255 << 8),
            &reader,
        );
        assert_ne!(s.active_mask() & (1 << 9), 0);

        // 4 ticks at 140 Hz ~ 28.6 ms = ~914 samples; render 1200 samples
        let mut buf = [0u32; 1200];
        s.render(&mut buf, &reader);
        assert!(buf.iter().any(|&w| w != 0));
        assert_eq!(s.active_mask() & (1 << 9), 0);

        // PC speaker sequence: 3 ticks of pitch 40 (~497 Hz)
        let pc = [40u8, 40, 40];
        let pc_reader = |addr: u32| -> u8 { pc[(addr - base) as usize] };
        s.exec(CMD_PCSPK_SEQ as u32 | (1 << 8), base, 3, 200, &pc_reader);
        assert_ne!(s.active_mask() & (1 << 10), 0);
        let mut pbuf = [0u32; 1000];
        s.render(&mut pbuf, &pc_reader);
        assert!(pbuf.iter().any(|&w| w != 0));
        assert_eq!(s.active_mask() & (1 << 10), 0);
    }

    #[test]
    fn imf_delay_ticks_exact() {
        let mut s = Synth::new();
        // 4 IMF events each with delay = 1 tick at 700 Hz -> 4 ticks = 4 * 32000/700 ~ 183 samples.
        // With the old off-by-one bug, delay=1 waited 2 ticks (8 ticks = 366 samples).
        let imf: [u8; 16] = [
            0x01, 0x20, 1, 0, // event 0: delay 1
            0x20, 0x01, 1, 0, // event 1: delay 1
            0x40, 0x00, 1, 0, // event 2: delay 1
            0x60, 0xf0, 1, 0, // event 3: delay 1
        ];
        let base = 0x1140_4000u32;
        let reader = |addr: u32| -> u8 { imf[(addr - base) as usize] };
        s.exec(
            CMD_OPL_MUSIC as u32 | (1 << 8),
            base,
            imf.len() as u32,
            700 << 16,
            &reader,
        );
        // After 100 samples (~2.19 ticks at 700 Hz), events 0, 1, 2 (pos=12) should have run.
        // (Tick 0 fires immediately on sample 1 -> pos=4; tick 1 at sample ~46 -> pos=8; tick 2 at sample ~92 -> pos=12.)
        let mut buf = [0u32; 100];
        s.render(&mut buf, &reader);
        assert_eq!(s.music_pos(), 12);
    }

    #[test]
    fn master_vol_zero_advances_and_mutes() {
        let mut s = Synth::new();
        s.master_vol = 0;
        let pc = [40u8, 40, 40];
        let base = 0x1140_5000u32;
        let reader = |addr: u32| -> u8 { pc[(addr - base) as usize] };
        s.exec(CMD_PCSPK_SEQ as u32 | (1 << 8), base, 3, 200, &reader);
        assert_ne!(s.active_mask() & (1 << 10), 0);
        assert!(s.is_audible());
        let mut buf = [0x1234_5678u32; 1000];
        s.render(&mut buf, &reader);
        assert!(buf.iter().all(|&w| w == 0));
        assert_eq!(s.active_mask() & (1 << 10), 0);
    }

    #[test]
    fn overflowing_addresses_rejected_safely() {
        let mut s = Synth::new();
        let reader = |_: u32| -> u8 { 0 };
        s.exec(
            CMD_OPL_MUSIC as u32 | (1 << 8),
            u32::MAX - 2,
            8,
            700 << 16,
            &reader,
        );
        assert_eq!(s.active_mask() & (1 << 8), 0);
        s.exec(
            CMD_OPL_SFX as u32 | (1 << 8),
            u32::MAX - 8,
            4,
            0xffff,
            &reader,
        );
        assert_eq!(s.active_mask() & (1 << 9), 0);
        s.exec(
            CMD_PCSPK_SEQ as u32 | (1 << 8),
            u32::MAX - 1,
            4,
            200,
            &reader,
        );
        assert_eq!(s.active_mask() & (1 << 10), 0);
        s.exec(
            CMD_PCM_PLAY as u32,
            u32::MAX - 1,
            4,
            8000 | (255 << 16),
            &reader,
        );
        assert_eq!(s.active_mask() & 1, 0);
    }

    #[test]
    fn voice_decay_without_duration_stops_and_slide_clamps() {
        let mut s = Synth::new();
        let reader = |_: u32| -> u8 { 0 };
        // dur_ms = 0, decay_ms = 5, huge freq_q8 with positive slide
        s.exec(
            CMD_VOICE as u32 | (1 << 16),
            u32::MAX,
            200 | (200 << 8),
            (1000i16 as u16 as u32) | (5 << 16),
            &reader,
        );
        assert_ne!(s.active_mask() & (1 << 16), 0);
        let mut buf = [0u32; 256]; // 8 ms > 5 ms decay
        s.render(&mut buf, &reader);
        assert_eq!(s.active_mask() & (1 << 16), 0);
    }

    #[test]
    fn pcm_single_frame_high_rate_loops_cleanly() {
        let mut s = Synth::new();
        let base = 0x1140_6000u32;
        let reader = |addr: u32| -> u8 { if addr == base { 255 } else { 128 } };
        // 1 U8 frame at 48000 Hz (> 32000 Hz -> step_fp > end_fp) with loop=1
        s.exec(
            CMD_PCM_PLAY as u32 | (1 << 24),
            base,
            1,
            48000 | (255 << 16) | (255 << 24),
            &reader,
        );
        let mut buf = [0u32; 64];
        s.render(&mut buf, &reader);
        assert_ne!(s.active_mask() & 1, 0);
    }

    #[test]
    fn opl2_percussive_zero_decay_zero_sustain_releases() {
        let mut opl = Opl2::new();
        opl.write(0x23, 0x01); // carrier ch 0: eg_typ=0 (percussive), mult=1
        opl.write(0x43, 0x00); // TL = 0
        opl.write(0x63, 0xf0); // AR = 15 (instant attack), DR = 0
        opl.write(0x83, 0x0f); // SL = 0, RR = 15 (fast release)
        opl.write(0xc0, 0x01); // additive
        opl.write(0xa0, 0x41);
        opl.write(0xb0, 0x31); // key on
        for _ in 0..4000 {
            opl.sample();
        }
        assert!(
            !opl.is_active(),
            "percussive DR=0 SL=0 operator should release to Off"
        );
    }

    #[test]
    fn pcm_stream_ring_wrap_pause_and_eof_drain() {
        let mut s = Synth::new();
        s.master_vol = 255;
        let base = 0x1140_8000u32;
        // 16-frame S16 stereo ring (64 bytes), distinct L/R values
        let mut ring = [0u8; 64];
        for i in 0..16u32 {
            let l: i16 = if (i & 1) == 0 { 16000 } else { -16000 };
            let r: i16 = if (i & 1) == 0 { -8000 } else { 8000 };
            let off = (i * 4) as usize;
            ring[off..off + 2].copy_from_slice(&l.to_le_bytes());
            ring[off + 2..off + 4].copy_from_slice(&r.to_le_bytes());
        }
        let reader = |addr: u32| -> u8 {
            if addr >= base && (addr - base) < ring.len() as u32 {
                ring[(addr - base) as usize]
            } else {
                0
            }
        };

        // Start stream at 32 kHz, vol L=255 R=255
        s.exec(
            CMD_PCM_STREAM as u32 | (1 << 8),
            base,
            16,
            32000 | (255 << 16) | (255 << 24),
            &reader,
        );
        assert_ne!(s.active_mask() & (1 << 11), 0);
        assert!(!s.is_audible()); // nothing written yet

        // Prefill ring (16 frames) and render 8 -> rd advances to 8
        s.set_stream_wr(16);
        assert!(s.is_audible());
        let mut out = [0u32; 8];
        s.render(&mut out, &reader);
        assert_eq!(s.stream_rd(), 8);
        let (l0, r0) = unpack(out[0]);
        assert!(l0 > 4000, "left should be loud positive, got {l0}");
        assert!(r0 < -2000, "right should be loud negative, got {r0}");

        // Pause: rd freezes and output goes silent (after DC tail)
        s.exec(CMD_PCM_STREAM as u32 | (2 << 8), 0, 0, 0, &reader);
        assert!(!s.stream.is_audible());
        s.render(&mut out, &reader);
        assert_eq!(s.stream_rd(), 8);

        // Resume and push 8 more frames across ring wrap (wr = 24)
        s.exec(CMD_PCM_STREAM as u32 | (3 << 8), 0, 0, 0, &reader);
        s.set_stream_wr(24);
        let mut out16 = [0u32; 16];
        s.render(&mut out16, &reader);
        assert_eq!(s.stream_rd(), 24);
        assert_ne!(s.active_mask() & (1 << 11), 0);

        // Signal EOF with final_wr = 24: drains 528 samples (2 DMA halves + PIO FIFO) then clears active bit
        s.exec(CMD_PCM_STREAM as u32 | (5 << 8), 24, 0, 0, &reader);
        assert_ne!(s.active_mask() & (1 << 11), 0);
        let mut drain = [0u32; 256];
        s.render(&mut drain, &reader);
        assert_ne!(s.active_mask() & (1 << 11), 0);
        s.render(&mut drain, &reader);
        // After 512 silent samples (2 DMA halves), still draining PIO TX FIFO
        assert_ne!(s.active_mask() & (1 << 11), 0);
        let mut fifo_tail = [0u32; 16];
        s.render(&mut fifo_tail, &reader);
        assert_eq!(s.active_mask() & (1 << 11), 0);
    }

    #[test]
    fn pcm_stream_startup_prefill_and_short_eof() {
        let mut s = Synth::new();
        s.master_vol = 255;
        let base = 0x1140_8400u32;
        // Alternating +/-12288 stereo square wave (avoids Synth's DC blocker)
        let reader = |addr: u32| -> u8 {
            let off = addr - base;
            let frame = off >> 2;
            let val: i16 = if (frame & 8) == 0 { 12288 } else { -12288 };
            let bytes = val.to_le_bytes();
            bytes[(off & 1) as usize]
        };

        s.exec(
            CMD_PCM_STREAM as u32 | (1 << 8),
            base,
            1024,
            48000 | (255 << 16) | (255 << 24),
            &reader,
        );
        // 48 kHz startup needs ceil(512 * 48000 / 32000) = 768 source frames
        s.set_stream_wr(256);
        assert!(
            !s.is_audible(),
            "256 frames at 48 kHz must wait for prefill"
        );
        let mut out = [0u32; 64];
        s.render(&mut out, &reader);
        assert_eq!(s.stream_rd(), 0);

        s.set_stream_wr(767);
        assert!(!s.is_audible(), "767 frames still below 768 prefill");

        s.set_stream_wr(768);
        assert!(s.is_audible(), "768 frames reaches 2-DMA-half prefill");
        let mut startup = [0u32; 512];
        s.render(&mut startup, &reader);
        assert_eq!(s.stream_rd(), 768);
        // Tail of the 512-sample startup fill still carries strong signal (no underrun)
        let (last_l, last_r) = unpack(startup[511]);
        assert!(
            last_l.abs() > 2000 && last_r.abs() > 2000,
            "startup underrun at sample 511: ({last_l}, {last_r})"
        );

        // Short clip (< prefill) bypasses prefill once EOF arrives
        s.reset();
        s.exec(
            CMD_PCM_STREAM as u32 | (1 << 8),
            base,
            1024,
            48000 | (255 << 16) | (255 << 24),
            &reader,
        );
        s.set_stream_wr(16);
        assert!(!s.is_audible());
        s.exec(CMD_PCM_STREAM as u32 | (5 << 8), 16, 0, 0, &reader);
        assert!(
            s.is_audible(),
            "EOF must bypass startup prefill for short clips"
        );
        let mut short_out = [0u32; 16];
        s.render(&mut short_out, &reader);
        assert_eq!(s.stream_rd(), 16);
    }

    #[test]
    fn pcm_stream_eof_carries_final_wr_without_prior_poll() {
        let mut s = Synth::new();
        s.master_vol = 255;
        let base = 0x1140_8800u32;
        let mut ring = [0u8; 64]; // 16 stereo frames
        for i in 0..8u32 {
            let l: i16 = 16000;
            let r: i16 = -12000;
            let off = (i * 4) as usize;
            ring[off..off + 2].copy_from_slice(&l.to_le_bytes());
            ring[off + 2..off + 4].copy_from_slice(&r.to_le_bytes());
        }
        let reader = |addr: u32| -> u8 {
            if addr >= base && (addr - base) < ring.len() as u32 {
                ring[(addr - base) as usize]
            } else {
                0
            }
        };

        // START stream; simulate Linux writing 8 frames and queuing EOF between
        // core 1's SND_STREAM_WR snapshot (still 0) and command drain.
        s.exec(
            CMD_PCM_STREAM as u32 | (1 << 8),
            base,
            16,
            32000 | (255 << 16) | (255 << 24),
            &reader,
        );
        s.exec(CMD_PCM_STREAM as u32 | (5 << 8), 8, 0, 0, &reader);
        assert_ne!(
            s.active_mask() & (1 << 11),
            0,
            "EOF with unconsumed final_wr must keep stream active"
        );
        assert!(s.is_audible());

        // Subsequent stale set_stream_wr must not overwrite latched final_wr
        s.set_stream_wr(0);
        let mut out = [0u32; 8];
        s.render(&mut out, &reader);
        assert_eq!(s.stream_rd(), 8);
        let (l0, r0) = unpack(out[0]);
        assert!(l0 > 4000, "left should render queued frames, got {l0}");
        assert!(r0 < -3000, "right should render queued frames, got {r0}");

        // Drains 528 silent samples then clears active
        let mut drain = [0u32; 528];
        s.render(&mut drain, &reader);
        assert_eq!(s.active_mask() & (1 << 11), 0);
    }

    #[test]
    fn pcm_stream_downsample_suppresses_nyquist_alias() {
        let mut s = Synth::new();
        s.master_vol = 255;
        let base = 0x1140_8c00u32;
        // 64 frames of 24 kHz Nyquist tone at 48 kHz (+16000, -16000, ...)
        let mut ring = [0u8; 256];
        for i in 0..64u32 {
            let v: i16 = if (i & 1) == 0 { 16000 } else { -16000 };
            let off = (i * 4) as usize;
            ring[off..off + 2].copy_from_slice(&v.to_le_bytes());
            ring[off + 2..off + 4].copy_from_slice(&v.to_le_bytes());
        }
        let reader = |addr: u32| -> u8 {
            if addr >= base && (addr - base) < ring.len() as u32 {
                ring[(addr - base) as usize]
            } else {
                0
            }
        };

        s.exec(
            CMD_PCM_STREAM as u32 | (1 << 8),
            base,
            64,
            48000 | (255 << 16) | (255 << 24),
            &reader,
        );
        s.set_stream_wr(64);
        let mut out = [0u32; 32];
        s.render(&mut out, &reader);
        let peak = out
            .iter()
            .map(|&w| {
                let (l, r) = unpack(w);
                l.abs().max(r.abs())
            })
            .max()
            .unwrap_or(0);
        assert_eq!(
            peak, 0,
            "48 kHz Nyquist (24 kHz) should null cleanly, got peak {peak}"
        );
    }

    #[test]
    fn pcm_stream_resampling_and_validation() {
        let mut s = Synth::new();
        let base = 0x1140_9000u32;
        let reader = |_addr: u32| -> u8 { 0 };

        // Reject non-power-of-2 capacity and overflowing address
        s.exec(
            CMD_PCM_STREAM as u32 | (1 << 8),
            base,
            100,
            44100 | (255 << 16) | (255 << 24),
            &reader,
        );
        assert_eq!(s.active_mask() & (1 << 11), 0);

        s.exec(
            CMD_PCM_STREAM as u32 | (1 << 8),
            u32::MAX - 8,
            16,
            44100 | (255 << 16) | (255 << 24),
            &reader,
        );
        assert_eq!(s.active_mask() & (1 << 11), 0);

        // Empty stream EOF completes immediately
        s.exec(
            CMD_PCM_STREAM as u32 | (1 << 8),
            base,
            64,
            44100 | (255 << 16) | (255 << 24),
            &reader,
        );
        assert_ne!(s.active_mask() & (1 << 11), 0);
        s.exec(CMD_PCM_STREAM as u32 | (5 << 8), 0, 0, 0, &reader);
        assert_eq!(s.active_mask() & (1 << 11), 0);

        // 44.1 kHz resampling advances > 32 frames per 32 output samples without overshooting wr
        s.exec(
            CMD_PCM_STREAM as u32 | (1 << 8),
            base,
            64,
            44100 | (255 << 16) | (255 << 24),
            &reader,
        );
        s.exec(CMD_PCM_STREAM as u32 | (5 << 8), 40, 0, 0, &reader);
        let mut out = [0u32; 32];
        s.render(&mut out, &reader);
        assert_eq!(s.stream_rd(), 40);
    }
}
