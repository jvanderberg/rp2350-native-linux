//! Fixed-point YM3812 (OPL2) 9-channel FM synthesizer at 32 kHz.
//!
//! Uses exact YM3812 log-sin / exp2 tables (`tables.rs`) and steps the
//! envelope generator and LFOs at the native 49,716 Hz rate via a fractional
//! accumulator so ADSR curves, tremolo, vibrato, and pitch match hardware.
//!
//! Channel 0 (used by Wolfenstein 3D for AdLib SFX) has its own stereo
//! volume (`sfx_vol_l`, `sfx_vol_r`); channels 1..8 (AdLib IMF music) scale
//! by `music_vol` so music can fade out independently of sound effects.

use crate::tables::{EXP2, LOGSIN};

/// Native YM3812 sample rate (49,716 Hz) divided by our 32,000 Hz output rate,
/// in 16.16 fixed point: `round(49716 / 32000 * 65536) = 101818`.
const NATIVE_STEP_FP: u32 = 101_818;

/// 2× frequency multiplier table (register `0x20` bits 3:0).
const MULT_2X: [u32; 16] = [1, 2, 4, 6, 8, 10, 12, 14, 16, 18, 20, 20, 24, 24, 30, 30];

/// Key Scale Level base table (indexed by top 4 bits of F-num, 0.75 dB units
/// scaled by 8 -> 0.1875 dB units matching `eg_level`).
const KSL_TABLE: [u8; 16] = [
    0, 32, 40, 45, 48, 51, 53, 55, 56, 58, 59, 60, 61, 62, 63, 64,
];

/// Map OPL2 register offset (0..31) to operator slot (0..17), or `0xff`.
const REG_TO_SLOT: [u8; 32] = [
    0, 1, 2, 3, 4, 5, 0xff, 0xff, 6, 7, 8, 9, 10, 11, 0xff, 0xff, 12, 13, 14, 15, 16, 17, 0xff,
    0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
];

/// Modulator slot for channels 0..8.
const MOD_SLOT: [usize; 9] = [0, 1, 2, 6, 7, 8, 12, 13, 14];
/// Carrier slot for channels 0..8.
const CAR_SLOT: [usize; 9] = [3, 4, 5, 9, 10, 11, 15, 16, 17];
/// Channel owning each slot 0..17.
const SLOT_CHAN: [usize; 18] = [0, 1, 2, 0, 1, 2, 3, 4, 5, 3, 4, 5, 6, 7, 8, 6, 7, 8];

/// YM3812 EG increment pattern (4 sub-rates × 8 steps).
const EG_INC: [[u8; 8]; 4] = [
    [0, 1, 0, 1, 0, 1, 0, 1],
    [0, 1, 0, 1, 1, 1, 0, 1],
    [0, 1, 1, 1, 0, 1, 1, 1],
    [0, 1, 1, 1, 1, 1, 1, 1],
];

/// Tremolo triangle depth table (0..26, scaled per AM depth bit).
const TREM_LEN: usize = 210;

#[derive(Clone, Copy, PartialEq, Eq)]
enum EgState {
    Off,
    Attack,
    Decay,
    Sustain,
    Release,
}

#[derive(Clone, Copy)]
struct Operator {
    // Register fields
    am: bool,
    vib: bool,
    eg_typ: bool, // true = sustain holds; false = percussive (releases after decay)
    ksr: bool,
    mult: u8,
    ksl: u8, // 0..3
    tl: u8,  // 0..63 (0.75 dB steps)
    ar: u8,  // 0..15
    dr: u8,  // 0..15
    sl: u8,  // 0..15 (sustain level)
    rr: u8,  // 0..15
    ws: u8,  // 0..3 waveform select

    // Runtime state
    phase: u32,      // 20-bit phase accumulator
    phase_inc: u32,  // precomputed 32 kHz phase step (when !vib)
    base_atten: u16, // precomputed (tl << 2) + ksl_atten
    eg_state: EgState,
    eg_level: u16, // 0 (loudest) .. 511 (silent), 0.1875 dB units
    key: u8,       // bit 0 = melodic key-on, bit 1 = rhythm key-on
    prev0: i16,    // feedback history
    prev1: i16,
}

impl Operator {
    const fn new() -> Self {
        Self {
            am: false,
            vib: false,
            eg_typ: false,
            ksr: false,
            mult: 0,
            ksl: 0,
            tl: 0,
            ar: 0,
            dr: 0,
            sl: 0,
            rr: 0,
            ws: 0,
            phase: 0,
            phase_inc: 0,
            base_atten: 0,
            eg_state: EgState::Off,
            eg_level: 511,
            key: 0,
            prev0: 0,
            prev1: 0,
        }
    }

    fn key_on(&mut self, mask: u8) {
        let was = self.key;
        self.key |= mask;
        if was == 0 && self.key != 0 {
            self.phase = 0;
            if self.ar == 15 {
                self.eg_level = 0;
                self.eg_state = EgState::Decay;
            } else if self.ar > 0 {
                self.eg_state = EgState::Attack;
            }
        }
    }

    fn key_off(&mut self, mask: u8) {
        let was = self.key;
        self.key &= !mask;
        if was != 0 && self.key == 0 && self.eg_state != EgState::Off {
            self.eg_state = if self.eg_level >= 511 {
                EgState::Off
            } else {
                EgState::Release
            };
        }
    }

    /// Key-scale level attenuation in 0.1875 dB units (`eg_level` units).
    #[inline]
    fn ksl_atten(&self, fnum: u16, block: u8) -> u16 {
        if self.ksl == 0 {
            return 0;
        }
        let base = KSL_TABLE[(fnum >> 6) as usize & 0xf] as i32;
        let v = base - 8 * (7 - block as i32);
        if v <= 0 {
            return 0;
        }
        // OPL2 KSL bit encoding: 00 = 0, 10 = 1.5 dB/oct, 01 = 3.0 dB/oct, 11 = 6.0 dB/oct.
        // KSL_TABLE is scaled at 1.5 dB/oct in 0.1875 dB units (8 units/octave).
        match self.ksl {
            1 => (v as u16) << 1, // 3.0 dB/oct
            2 => v as u16,        // 1.5 dB/oct
            _ => (v as u16) << 2, // 6.0 dB/oct
        }
    }

    /// Step envelope generator by one native 49.7 kHz tick.
    #[inline]
    fn step_eg(&mut self, eg_cnt: u32, key_code: u8) {
        if matches!(self.eg_state, EgState::Decay) {
            let sl_atten = if self.sl == 15 {
                511
            } else {
                (self.sl as u16) << 4
            };
            if self.eg_level >= sl_atten {
                self.eg_state = if self.eg_typ {
                    EgState::Sustain
                } else {
                    EgState::Release
                };
            }
        }
        let rate4 = match self.eg_state {
            EgState::Off | EgState::Sustain => return,
            EgState::Attack => self.ar,
            EgState::Decay => self.dr,
            EgState::Release => self.rr,
        };
        if rate4 == 0 {
            return;
        }
        let rof = if self.ksr { key_code } else { key_code >> 2 };
        let rate = ((rate4 << 2) + rof).min(63);
        let rate_hi = (rate >> 2) as u32;
        let shift = 12u32.saturating_sub(rate_hi);
        if shift > 0 && (eg_cnt & ((1u32 << shift) - 1)) != 0 {
            return;
        }
        let step_idx = ((eg_cnt >> shift) & 7) as usize;
        let inc = match rate_hi {
            15 => 4,
            14 => EG_INC[(rate & 3) as usize][step_idx] << 2,
            13 => EG_INC[(rate & 3) as usize][step_idx] << 1,
            _ => EG_INC[(rate & 3) as usize][step_idx],
        };
        if inc == 0 {
            return;
        }

        match self.eg_state {
            EgState::Attack => {
                if rate >= 60 {
                    self.eg_level = 0;
                } else {
                    // YM3812 exponential attack: level += (~(level as i32) * inc) >> 3.
                    // Signed arithmetic shift guarantees delta <= -1 whenever inc > 0.
                    let delta = ((!(self.eg_level as i32)) * (inc as i32)) >> 3;
                    let next = (self.eg_level as i32) + delta;
                    self.eg_level = next.clamp(0, 511) as u16;
                }
                if self.eg_level == 0 {
                    self.eg_state = EgState::Decay;
                }
            }
            EgState::Decay => {
                self.eg_level = self.eg_level.saturating_add(inc as u16).min(511);
                let sl_atten = if self.sl == 15 {
                    511
                } else {
                    (self.sl as u16) << 4
                };
                if self.eg_level >= sl_atten {
                    self.eg_state = if self.eg_typ {
                        EgState::Sustain
                    } else {
                        EgState::Release
                    };
                }
            }
            EgState::Release => {
                self.eg_level = self.eg_level.saturating_add(inc as u16).min(511);
                if self.eg_level >= 511 {
                    self.eg_level = 511;
                    self.eg_state = EgState::Off;
                }
            }
            EgState::Off | EgState::Sustain => {}
        }
    }

    /// Evaluate waveform at 10-bit phase (`0..1023`) with total 9-bit attenuation (`0..511`).
    #[inline]
    fn calc(&self, phase10: u32, total_atten: u16, wse: bool) -> i16 {
        if total_atten >= 511 {
            return 0;
        }
        let ws = if wse { self.ws } else { 0 };
        let p = phase10 & 0x3ff;
        let q = p >> 8; // quadrant 0..3
        let (neg, idx) = match ws {
            0 => {
                // Full sine
                let idx = if (q & 1) == 0 {
                    p & 0xff
                } else {
                    255 - (p & 0xff)
                };
                (q >= 2, idx)
            }
            1 => {
                // Half sine (zero for negative half)
                if q >= 2 {
                    return 0;
                }
                let idx = if q == 0 { p & 0xff } else { 255 - (p & 0xff) };
                (false, idx)
            }
            2 => {
                // Abs sine
                let idx = if (q & 1) == 0 {
                    p & 0xff
                } else {
                    255 - (p & 0xff)
                };
                (false, idx)
            }
            _ => {
                // Quarter sine (first and third quadrants only, positive)
                if (q & 1) != 0 {
                    return 0;
                }
                (false, p & 0xff)
            }
        };
        let log_val = LOGSIN[idx as usize] as u32 + ((total_atten as u32) << 3);
        let shift = log_val >> 8;
        if shift >= 13 {
            return 0;
        }
        let lin = ((EXP2[(log_val & 0xff) as usize] as i32 + 1024) << 1) >> shift;
        if neg { -(lin as i16) } else { lin as i16 }
    }
}

#[derive(Clone, Copy)]
struct Channel {
    fnum: u16,  // 10-bit (0..1023)
    block: u8,  // 3-bit octave (0..7)
    fb: u8,     // 3-bit feedback (0..7)
    conn: bool, // false = FM, true = additive
}

impl Channel {
    const fn new() -> Self {
        Self {
            fnum: 0,
            block: 0,
            fb: 0,
            conn: false,
        }
    }

    #[inline]
    fn key_code(&self, note_sel: bool) -> u8 {
        let bit = if note_sel {
            (self.fnum >> 8) & 1
        } else {
            (self.fnum >> 9) & 1
        };
        (self.block << 1) | (bit as u8)
    }
}

/// 9-channel YM3812 (OPL2) FM synthesizer.
pub struct Opl2 {
    ops: [Operator; 18],
    chans: [Channel; 9],
    wse: bool,       // reg 0x01 bit 5: waveform select enable
    note_sel: bool,  // reg 0x08 bit 6: keyboard split
    am_depth: bool,  // reg 0xBD bit 7: 4.8 dB vs 1.0 dB
    vib_depth: bool, // reg 0xBD bit 6: 14 cent vs 7 cent
    rhythm: bool,    // reg 0xBD bit 5: percussion mode
    bd_reg: u8,      // last reg 0xBD value

    // Timing / LFO state
    native_frac: u32,
    eg_cnt: u32,
    lfo_am_cnt: u32,
    lfo_pm_cnt: u32,
    lfsr: u32,
    op_active_mask: u32, // bit s set iff ops[s].eg_state != Off
    eg_active_mask: u32, // bit s set iff ops[s].eg_state in {Attack, Decay, Release}

    // Independent gains (0..255)
    pub music_vol: u8,
    pub sfx_vol_l: u8,
    pub sfx_vol_r: u8,
}

impl Default for Opl2 {
    fn default() -> Self {
        Self::new()
    }
}

impl Opl2 {
    pub const fn new() -> Self {
        Self {
            ops: [Operator::new(); 18],
            chans: [Channel::new(); 9],
            wse: false,
            note_sel: false,
            am_depth: false,
            vib_depth: false,
            rhythm: false,
            bd_reg: 0,
            native_frac: 0,
            eg_cnt: 0,
            lfo_am_cnt: 0,
            lfo_pm_cnt: 0,
            lfsr: 1,
            op_active_mask: 0,
            eg_active_mask: 0,
            music_vol: 255,
            sfx_vol_l: 255,
            sfx_vol_r: 255,
        }
    }

    #[inline]
    fn sync_slot_mask(&mut self, slot: usize) {
        let bit = 1u32 << slot;
        match self.ops[slot].eg_state {
            EgState::Off => {
                self.op_active_mask &= !bit;
                self.eg_active_mask &= !bit;
            }
            EgState::Sustain => {
                self.op_active_mask |= bit;
                self.eg_active_mask &= !bit;
            }
            EgState::Attack | EgState::Decay | EgState::Release => {
                self.op_active_mask |= bit;
                self.eg_active_mask |= bit;
            }
        }
    }

    pub fn reset(&mut self) {
        *self = Self::new();
    }

    /// Silence music channels 1..8 (and rhythm) while leaving SFX channel 0 intact.
    pub fn silence_music(&mut self) {
        for ch in 1..9 {
            let m = MOD_SLOT[ch];
            let c = CAR_SLOT[ch];
            self.ops[m].key = 0;
            self.ops[m].eg_state = EgState::Off;
            self.ops[m].eg_level = 511;
            self.sync_slot_mask(m);
            self.ops[c].key = 0;
            self.ops[c].eg_state = EgState::Off;
            self.ops[c].eg_level = 511;
            self.sync_slot_mask(c);
        }
        self.rhythm = false;
        self.bd_reg &= !0x3f;
    }

    /// Silence SFX channel 0.
    pub fn silence_sfx(&mut self) {
        let m = MOD_SLOT[0];
        let c = CAR_SLOT[0];
        self.ops[m].key = 0;
        self.ops[m].eg_state = EgState::Off;
        self.ops[m].eg_level = 511;
        self.sync_slot_mask(m);
        self.ops[c].key = 0;
        self.ops[c].eg_state = EgState::Off;
        self.ops[c].eg_level = 511;
        self.sync_slot_mask(c);
    }

    /// True if any operator is currently producing audible output.
    pub fn is_active(&self) -> bool {
        self.op_active_mask != 0
    }

    fn update_op(&mut self, slot: usize) {
        let ch = SLOT_CHAN[slot];
        let chan = self.chans[ch];
        let op = &mut self.ops[slot];
        let native = (((chan.fnum as u32) << chan.block) * MULT_2X[op.mult as usize]) >> 1;
        op.phase_inc = ((native as u64 * NATIVE_STEP_FP as u64) >> 16) as u32;
        op.base_atten = ((op.tl as u16) << 2) + op.ksl_atten(chan.fnum, chan.block);
    }

    /// Write a YM3812 register `(reg, val)`.
    pub fn write(&mut self, reg: u8, val: u8) {
        match reg {
            0x01 => self.wse = (val & 0x20) != 0,
            0x08 => self.note_sel = (val & 0x40) != 0,
            0x20..=0x35 => {
                let s = REG_TO_SLOT[(reg - 0x20) as usize] as usize;
                if let Some(op) = self.ops.get_mut(s) {
                    op.am = (val & 0x80) != 0;
                    op.vib = (val & 0x40) != 0;
                    op.eg_typ = (val & 0x20) != 0;
                    op.ksr = (val & 0x10) != 0;
                    op.mult = val & 0x0f;
                    self.update_op(s);
                }
            }
            0x40..=0x55 => {
                let s = REG_TO_SLOT[(reg - 0x40) as usize] as usize;
                if let Some(op) = self.ops.get_mut(s) {
                    op.ksl = val >> 6;
                    op.tl = val & 0x3f;
                    self.update_op(s);
                }
            }
            0x60..=0x75 => {
                let s = REG_TO_SLOT[(reg - 0x60) as usize];
                if let Some(op) = self.ops.get_mut(s as usize) {
                    op.ar = val >> 4;
                    op.dr = val & 0x0f;
                }
            }
            0x80..=0x95 => {
                let s = REG_TO_SLOT[(reg - 0x80) as usize];
                if let Some(op) = self.ops.get_mut(s as usize) {
                    op.sl = val >> 4;
                    op.rr = val & 0x0f;
                }
            }
            0xa0..=0xa8 => {
                let ch = (reg - 0xa0) as usize;
                self.chans[ch].fnum = (self.chans[ch].fnum & 0x300) | (val as u16);
                self.update_op(MOD_SLOT[ch]);
                self.update_op(CAR_SLOT[ch]);
            }
            0xb0..=0xb8 => {
                let ch = (reg - 0xb0) as usize;
                self.chans[ch].fnum = (self.chans[ch].fnum & 0x0ff) | (((val & 0x03) as u16) << 8);
                self.chans[ch].block = (val >> 2) & 0x07;
                let kon = (val & 0x20) != 0;
                let m = MOD_SLOT[ch];
                let c = CAR_SLOT[ch];
                self.update_op(m);
                self.update_op(c);
                if kon {
                    self.ops[m].key_on(1);
                    self.ops[c].key_on(1);
                } else {
                    self.ops[m].key_off(1);
                    self.ops[c].key_off(1);
                }
                self.sync_slot_mask(m);
                self.sync_slot_mask(c);
            }
            0xbd => {
                self.am_depth = (val & 0x80) != 0;
                self.vib_depth = (val & 0x40) != 0;
                let prev_r = self.rhythm;
                self.rhythm = (val & 0x20) != 0;
                self.bd_reg = val;
                if self.rhythm {
                    // BD: ch 6 mod(12) + car(15), HH: ch 7 mod(13), SD: ch 7 car(16),
                    // TOM: ch 8 mod(14), CYM: ch 8 car(17)
                    for &(slot, mask) in &[
                        (12usize, 0x10u8),
                        (15, 0x10),
                        (13, 0x01),
                        (16, 0x08),
                        (14, 0x04),
                        (17, 0x02),
                    ] {
                        if (val & mask) != 0 {
                            self.ops[slot].key_on(2);
                        } else {
                            self.ops[slot].key_off(2);
                        }
                        self.sync_slot_mask(slot);
                    }
                } else if prev_r {
                    for &s in &[12usize, 13, 14, 15, 16, 17] {
                        self.ops[s].key_off(2);
                        self.sync_slot_mask(s);
                    }
                }
            }
            0xc0..=0xc8 => {
                let ch = (reg - 0xc0) as usize;
                self.chans[ch].fb = (val >> 1) & 0x07;
                self.chans[ch].conn = (val & 0x01) != 0;
            }
            0xe0..=0xf5 => {
                let s = REG_TO_SLOT[(reg - 0xe0) as usize];
                if let Some(op) = self.ops.get_mut(s as usize) {
                    op.ws = val & 0x03;
                }
            }
            _ => {}
        }
    }

    /// Generate one stereo `(left, right)` sample at 32 kHz.
    #[inline(never)]
    pub fn sample(&mut self) -> (i32, i32) {
        // Advance native 49.7 kHz timing (1 or 2 ticks per 32 kHz sample)
        self.native_frac += NATIVE_STEP_FP;
        let ticks = self.native_frac >> 16;
        self.native_frac &= 0xffff;

        for _ in 0..ticks {
            self.eg_cnt = self.eg_cnt.wrapping_add(1);
            // Step LFSR noise
            let bit = ((self.lfsr) ^ (self.lfsr >> 14) ^ (self.lfsr >> 15) ^ (self.lfsr >> 22)) & 1;
            self.lfsr = (self.lfsr >> 1) | (bit << 22);
            // Step AM/PM LFO counters
            if (self.eg_cnt & 63) == 0 {
                let next = self.lfo_am_cnt + 1;
                self.lfo_am_cnt = if next >= TREM_LEN as u32 { 0 } else { next };
            }
            if (self.eg_cnt & 1023) == 0 {
                self.lfo_pm_cnt = (self.lfo_pm_cnt + 1) & 7;
            }
            // Step envelopes only for operators currently in Attack/Decay/Release.
            let mut m = self.eg_active_mask;
            while m != 0 {
                let s = m.trailing_zeros() as usize;
                m &= m - 1;
                let ch = SLOT_CHAN[s];
                let kc = self.chans[ch].key_code(self.note_sel);
                let prev = self.ops[s].eg_state;
                self.ops[s].step_eg(self.eg_cnt, kc);
                if self.ops[s].eg_state != prev {
                    self.sync_slot_mask(s);
                }
            }
        }

        if self.op_active_mask == 0 && !self.rhythm {
            return (0, 0);
        }

        // Compute current tremolo attenuation (0..26 in 0.1875 dB units)
        let am_pos = self.lfo_am_cnt as usize;
        let tri = if am_pos < TREM_LEN / 2 {
            am_pos / 4
        } else {
            (TREM_LEN - 1 - am_pos) / 4
        };
        let trem = if self.am_depth {
            tri.min(26) as u16
        } else {
            (tri >> 2) as u16
        };

        // Vibrato delta multiplier for top 3 bits of fnum
        let pm_step = self.lfo_pm_cnt & 7;

        let mut music_sum = 0i32;
        let mut sfx_sum = 0i32;

        let melodic_end = if self.rhythm { 6 } else { 9 };
        let active = self.op_active_mask;
        for ch in 0..melodic_end {
            let m_idx = MOD_SLOT[ch];
            let c_idx = CAR_SLOT[ch];
            if (active & ((1u32 << m_idx) | (1u32 << c_idx))) == 0 {
                continue;
            }
            let chan = self.chans[ch];
            let out = self.eval_melodic_chan(chan, m_idx, c_idx, trem, pm_step);
            if ch == 0 {
                sfx_sum += out;
            } else {
                music_sum += out;
            }
        }

        if self.rhythm {
            music_sum += self.eval_rhythm(trem, pm_step);
        }

        // Scale music (channels 1..8) and SFX (channel 0) independently
        let m_scaled = (music_sum * self.music_vol as i32) >> 8;
        let l = m_scaled + ((sfx_sum * self.sfx_vol_l as i32) >> 8);
        let r = m_scaled + ((sfx_sum * self.sfx_vol_r as i32) >> 8);
        (l, r)
    }

    #[inline]
    fn phase_inc(&self, chan: Channel, op: &Operator, pm_step: u32) -> u32 {
        if !op.vib {
            return op.phase_inc;
        }
        let mut fnum = chan.fnum as i32;
        let mut delta = (fnum >> 7) & 7;
        if !self.vib_depth {
            delta >>= 1;
        }
        match pm_step {
            1 | 3 => delta >>= 1,
            2 => {}
            5 | 7 => delta = -(delta >> 1),
            6 => delta = -delta,
            _ => return op.phase_inc,
        }
        fnum = (fnum + delta).max(0);
        let native = (((fnum as u32) << chan.block) * MULT_2X[op.mult as usize]) >> 1;
        ((native as u64 * NATIVE_STEP_FP as u64) >> 16) as u32
    }

    #[inline]
    fn eval_melodic_chan(
        &mut self,
        chan: Channel,
        m_idx: usize,
        c_idx: usize,
        trem: u16,
        pm_step: u32,
    ) -> i32 {
        // Modulator
        let m_out = if self.ops[m_idx].eg_state != EgState::Off {
            let m_inc = self.phase_inc(chan, &self.ops[m_idx], pm_step);
            let m_op = &mut self.ops[m_idx];
            let fb_mod = if chan.fb != 0 {
                ((m_op.prev0 as i32 + m_op.prev1 as i32) >> (9 - chan.fb)) as u32
            } else {
                0
            };
            let phase10 = (m_op.phase >> 10).wrapping_add(fb_mod);
            m_op.phase = m_op.phase.wrapping_add(m_inc) & 0x000f_ffff;
            let atten = (m_op.eg_level + m_op.base_atten + if m_op.am { trem } else { 0 }).min(511);
            let out = m_op.calc(phase10, atten, self.wse);
            m_op.prev1 = m_op.prev0;
            m_op.prev0 = out;
            out
        } else {
            let m_op = &mut self.ops[m_idx];
            m_op.prev1 = 0;
            m_op.prev0 = 0;
            0
        };

        // Carrier
        let c_out = if self.ops[c_idx].eg_state != EgState::Off {
            let c_inc = self.phase_inc(chan, &self.ops[c_idx], pm_step);
            let c_op = &mut self.ops[c_idx];
            let mod_in = if chan.conn {
                0
            } else {
                (m_out as i32 >> 1) as u32
            };
            let phase10 = (c_op.phase >> 10).wrapping_add(mod_in);
            c_op.phase = c_op.phase.wrapping_add(c_inc) & 0x000f_ffff;
            let atten = (c_op.eg_level + c_op.base_atten + if c_op.am { trem } else { 0 }).min(511);
            c_op.calc(phase10, atten, self.wse)
        } else {
            0
        };

        if chan.conn {
            m_out as i32 + c_out as i32
        } else {
            c_out as i32
        }
    }

    /// Evaluate rhythm percussion channels 6, 7, 8 when `0xBD` bit 5 is set.
    #[inline(never)]
    fn eval_rhythm(&mut self, trem: u16, pm_step: u32) -> i32 {
        let mut sum = 0i32;
        // Bass Drum (channel 6, slots 12 & 15): normal 2-op FM, doubled output
        let ch6 = self.chans[6];
        if self.ops[12].eg_state != EgState::Off || self.ops[15].eg_state != EgState::Off {
            sum += self.eval_melodic_chan(ch6, 12, 15, trem, pm_step) << 1;
        }

        // Advance phase on HH (13) and CYM (17) for YM3812 shared phase bit
        let hh_inc = self.phase_inc(self.chans[7], &self.ops[13], pm_step);
        let cym_inc = self.phase_inc(self.chans[8], &self.ops[17], pm_step);
        let hh_p = self.ops[13].phase >> 10;
        let cym_p = self.ops[17].phase >> 10;
        self.ops[13].phase = self.ops[13].phase.wrapping_add(hh_inc) & 0x000f_ffff;
        self.ops[17].phase = self.ops[17].phase.wrapping_add(cym_inc) & 0x000f_ffff;

        let rm_bit = ((((hh_p >> 2) ^ (hh_p >> 7)) & 1) | ((hh_p >> 3) & 1))
            | (((cym_p >> 5) ^ (cym_p >> 3)) & 1);
        let noise = self.lfsr & 1;

        // Hi-Hat (slot 13)
        if self.ops[13].eg_state != EgState::Off {
            let phase10 = if rm_bit != 0 {
                if noise != 0 { 0x2d0 } else { 0x234 }
            } else if noise != 0 {
                0x034
            } else {
                0x0d0
            };
            let op = &self.ops[13];
            let atten = (op.eg_level + op.base_atten + if op.am { trem } else { 0 }).min(511);
            sum += (op.calc(phase10, atten, self.wse) as i32) << 1;
        }

        // Snare Drum (slot 16)
        if self.ops[16].eg_state != EgState::Off {
            let phase10 = if (hh_p & 0x100) != 0 {
                if noise != 0 { 0x300 } else { 0x200 }
            } else if noise != 0 {
                0x100
            } else {
                0x000
            };
            let op = &self.ops[16];
            let atten = (op.eg_level + op.base_atten + if op.am { trem } else { 0 }).min(511);
            sum += (op.calc(phase10, atten, self.wse) as i32) << 1;
        }

        // Tom-Tom (slot 14)
        if self.ops[14].eg_state != EgState::Off {
            let inc = self.phase_inc(self.chans[8], &self.ops[14], pm_step);
            let op = &mut self.ops[14];
            let p10 = op.phase >> 10;
            op.phase = op.phase.wrapping_add(inc) & 0x000f_ffff;
            let atten = (op.eg_level + op.base_atten + if op.am { trem } else { 0 }).min(511);
            sum += (op.calc(p10, atten, self.wse) as i32) << 1;
        }

        // Top Cymbal (slot 17)
        if self.ops[17].eg_state != EgState::Off {
            let phase10 = if rm_bit != 0 { 0x300 } else { 0x100 };
            let op = &self.ops[17];
            let atten = (op.eg_level + op.base_atten + if op.am { trem } else { 0 }).min(511);
            sum += (op.calc(phase10, atten, self.wse) as i32) << 1;
        }

        sum
    }
}
