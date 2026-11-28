//! Thumb-2 (ARMv7-M) instruction encodings.
//!
//! Every function returns the shortest encoding for its operands, or
//! `None` when there is none. `it` says whether the instruction sits in
//! an IT block, which changes what the 16-bit data-processing forms do to
//! the flags (see [`Flags`]). Branch offsets are relative to the
//! instruction's address + 4 (the Thumb PC).
//!
//! Register operands are checked by `debug_assert!` only: `pc` is never a
//! data register, and `sp` appears only in the forms that allow it
//! (`add`/`sub` with `sp` as rd or rn, `add` with `sp` as rm, `mov`
//! between registers, `cmp sp, rm`, load/store and `ldm`/`stm` bases).
//! A failure there is a lowering bug.

use super::{Cond, Flags, Ins, Op2, Reg, Shift, ShiftKind};

/// A data-processing operation `rd = rn op op2`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dp {
    And,
    Bic,
    Orr,
    Orn,
    Eor,
    Add,
    Adc,
    Sbc,
    Sub,
    Rsb,
}

impl Dp {
    /// The `op` field of the 32-bit encodings.
    fn op(self) -> u32 {
        match self {
            Dp::And => 0,
            Dp::Bic => 1,
            Dp::Orr => 2,
            Dp::Orn => 3,
            Dp::Eor => 4,
            Dp::Add => 8,
            Dp::Adc => 10,
            Dp::Sbc => 11,
            Dp::Sub => 13,
            Dp::Rsb => 14,
        }
    }

    /// The opcode of the 16-bit `op rdn, rm` form.
    fn narrow(self) -> Option<u32> {
        match self {
            Dp::And => Some(0),
            Dp::Eor => Some(1),
            Dp::Adc => Some(5),
            Dp::Sbc => Some(6),
            Dp::Orr => Some(12),
            Dp::Bic => Some(14),
            _ => None,
        }
    }

    fn commutes(self) -> bool {
        matches!(self, Dp::And | Dp::Orr | Dp::Eor | Dp::Add | Dp::Adc)
    }

    /// An equivalent operation on a transformed immediate: `add #c` is
    /// `sub #-c`, `and #c` is `bic #~c`, `adc #c` is `sbc #~c`. For the
    /// arithmetic pairs all four flags agree (the immediates where they
    /// would not, 0 and 0x80000000, are encodable as they stand). For the
    /// logical pairs N and Z agree; C after a logical op with an
    /// immediate is not something the code generator reads.
    fn alt(self, c: u32) -> Option<(Dp, u32)> {
        match self {
            Dp::Add => Some((Dp::Sub, c.wrapping_neg())),
            Dp::Sub => Some((Dp::Add, c.wrapping_neg())),
            Dp::And => Some((Dp::Bic, !c)),
            Dp::Bic => Some((Dp::And, !c)),
            Dp::Orr => Some((Dp::Orn, !c)),
            Dp::Orn => Some((Dp::Orr, !c)),
            Dp::Adc => Some((Dp::Sbc, !c)),
            Dp::Sbc => Some((Dp::Adc, !c)),
            _ => None,
        }
    }
}

/// A flag-only comparison of `rn` with `op2`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Test {
    Tst,
    Teq,
    Cmn,
    Cmp,
}

/// The extend instructions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ext {
    Sxth,
    Sxtb,
    Uxth,
    Uxtb,
}

/// Memory access widths. `Sb`/`Sh` are the sign-extending loads; a
/// store of them is the same as a store of `B`/`H`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mem {
    B,
    H,
    W,
    Sb,
    Sh,
}

impl Mem {
    fn size(self) -> u32 {
        match self {
            Mem::B | Mem::Sb => 0,
            Mem::H | Mem::Sh => 1,
            Mem::W => 2,
        }
    }

    fn signed(self) -> bool {
        matches!(self, Mem::Sb | Mem::Sh)
    }
}

/// A load/store address.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Addr {
    /// `[rn, #off]`: -255..=4095
    Off(Reg, i32),
    /// `[rn, rm, lsl #sh]`: sh 0..=3
    Idx(Reg, Reg, u8),
    /// `[rn, #off]!`: -255..=255
    Pre(Reg, i32),
    /// `[rn], #off`: -255..=255
    Post(Reg, i32),
}

// ---------------------------------------------------------------------------
// immediates

/// The Thumb-2 modified immediate for `v`, as the 12-bit `i:imm3:imm8`
/// value, or `None` (ported from `t2_imm` in tcc's `arm-thumb-gen.c`).
pub fn t2_imm(v: u32) -> Option<u32> {
    let b = v & 0xff;
    if v < 256 {
        return Some(v);
    }
    if v == (b | b << 16) {
        return Some(0x100 | b);
    }
    if v == b.wrapping_mul(0x0101_0101) {
        return Some(0x300 | b);
    }
    let b = (v >> 8) & 0xff;
    if v == (b << 8 | b << 24) {
        return Some(0x200 | b);
    }
    let mut n = 8;
    while n < 32 {
        let x = v.rotate_left(n);
        if x < 256 && x & 0x80 != 0 {
            return Some(n << 7 | (x & 0x7f));
        }
        n += 1;
    }
    None
}

/// The 12-bit immediate fields i:imm3:imm8 in their instruction bits.
fn immfield(imm12: u32) -> u32 {
    ((imm12 & 0x800) << 15) | ((imm12 & 0x700) << 4) | (imm12 & 0xff)
}

/// The imm4:i:imm3:imm8 fields of `movw`/`movt`.
fn imm16field(v: u32) -> u32 {
    ((v >> 12 & 0xf) << 16) | ((v >> 11 & 1) << 26) | ((v >> 8 & 7) << 12) | (v & 0xff)
}

/// Whether `op{s} rd, rn, #v` has a 32-bit encoding for some `rd`/`rn`
/// (other than `sp`/`pc`): the code generator's test for folding a
/// constant into an instruction.
pub fn dp_imm_ok(op: Dp, f: Flags, v: u32) -> bool {
    dp_imm(op, f, false, Reg::R8, Reg::R8, v).is_some()
}

/// Whether `cmp`/`cmn`/`tst`/`teq rn, #v` is encodable.
pub fn test_imm_ok(op: Test, v: u32) -> bool {
    test(op, Reg::R8, Op2::Imm(v)).is_some()
}

/// Whether a load/store of `m` reaches `[rn, #off]`.
pub fn off_ok(off: i32) -> bool {
    (-255..=4095).contains(&off)
}

// ---------------------------------------------------------------------------
// flags

/// May a 16-bit encoding that sets the flags outside an IT block (and
/// keeps them inside one) be used?
fn narrow_ok(f: Flags, it: bool) -> bool {
    match f {
        Flags::Any => true,
        Flags::Set => !it,
        Flags::Keep => it,
    }
}

/// The S bit of a 32-bit encoding.
fn sbit(f: Flags) -> u32 {
    ((f == Flags::Set) as u32) << 20
}

/// The imm3:imm2:type fields of a constant shift (lsr/asr #32 encode as 0).
fn shiftfield(sh: Shift) -> u32 {
    let a = (sh.amt & 31) as u32;
    (a & 0x1c) << 10 | (a & 3) << 6 | (sh.kind as u32) << 4
}

fn shift_valid(sh: Shift) -> bool {
    match sh.kind {
        ShiftKind::Lsl => sh.amt <= 31,
        ShiftKind::Lsr | ShiftKind::Asr => (1..=32).contains(&sh.amt),
        ShiftKind::Ror => (1..=31).contains(&sh.amt),
    }
}

// ---------------------------------------------------------------------------
// register checks (debug builds only)

/// A data register: anything but sp and pc.
#[inline]
fn gp(r: Reg) {
    debug_assert!(r != Reg::SP && r != Reg::PC, "sp/pc as a data register");
}

#[inline]
fn not_pc(r: Reg) {
    debug_assert!(r != Reg::PC, "pc as an operand");
}

/// A register list for ldm/pop (`load`) or stm/push: never sp; pc only
/// in a load, and not together with lr.
#[inline]
fn list_ok(load: bool, list: u16) {
    debug_assert!(list & Reg::SP.bit() == 0, "sp in a register list");
    debug_assert!(
        if load { list & 0xc000 != 0xc000 } else { list & Reg::PC.bit() == 0 },
        "pc in a store list, or lr and pc in a load list"
    );
}

// ---------------------------------------------------------------------------
// data processing

/// `op{s} rd, rn, op2`.
pub fn dp(op: Dp, f: Flags, it: bool, rd: Reg, rn: Reg, b: Op2) -> Option<Ins> {
    let sp_ok = matches!(op, Dp::Add | Dp::Sub);
    for r in [rd, rn] {
        not_pc(r);
        debug_assert!(sp_ok || r != Reg::SP, "sp in {:?}", op);
    }
    if let Op2::Reg(rm, _) = b {
        not_pc(rm);
        debug_assert!(op == Dp::Add || rm != Reg::SP, "sp as rm of {:?}", op);
    }
    match b {
        Op2::Imm(v) => dp_imm(op, f, it, rd, rn, v),
        Op2::Reg(rm, sh) => dp_reg(op, f, it, rd, rn, rm, sh),
    }
}

fn dp_reg(op: Dp, f: Flags, it: bool, rd: Reg, rn: Reg, rm: Reg, sh: Shift) -> Option<Ins> {
    if !shift_valid(sh) {
        return None;
    }
    if sh.is_none() {
        let low = rd.low() && rn.low() && rm.low();
        if low && narrow_ok(f, it) {
            match op {
                Dp::Add => return Some(Ins::N((0x1800 | rm.n() << 6 | rn.n() << 3 | rd.n()) as u16)),
                Dp::Sub => return Some(Ins::N((0x1A00 | rm.n() << 6 | rn.n() << 3 | rd.n()) as u16)),
                _ => {}
            }
            if let Some(n) = op.narrow() {
                if rd == rn {
                    return Some(Ins::N((0x4000 | n << 6 | rm.n() << 3 | rd.n()) as u16));
                }
                if rd == rm && op.commutes() {
                    return Some(Ins::N((0x4000 | n << 6 | rn.n() << 3 | rd.n()) as u16));
                }
            }
        }
        // add rdn, rm: any registers, never the flags
        if op == Dp::Add && f != Flags::Set && rd != Reg::PC {
            let other = if rd == rn {
                Some(rm)
            } else if rd == rm {
                Some(rn)
            } else {
                None
            };
            if let Some(m) = other {
                if m != Reg::PC {
                    return Some(Ins::N(
                        (0x4400 | (rd.n() & 8) << 4 | m.n() << 3 | (rd.n() & 7)) as u16,
                    ));
                }
            }
        }
    }
    Some(Ins::W(
        0xEA00_0000 | op.op() << 21 | sbit(f) | rn.n() << 16 | shiftfield(sh) | rd.n() << 8 | rm.n(),
    ))
}

/// The 16-bit forms of `add`/`sub` with an immediate.
fn addsub_imm16(op: Dp, f: Flags, it: bool, rd: Reg, rn: Reg, c: u32) -> Option<Ins> {
    let sub = (op == Dp::Sub) as u32;
    if rd == Reg::SP && rn == Reg::SP && f != Flags::Set && c % 4 == 0 && c <= 508 {
        return Some(Ins::N((0xB000 | sub << 7 | c / 4) as u16));
    }
    if op == Dp::Add && rd.low() && rn == Reg::SP && f != Flags::Set && c % 4 == 0 && c <= 1020 {
        return Some(Ins::N((0xA800 | rd.n() << 8 | c / 4) as u16));
    }
    if rd.low() && rn.low() && narrow_ok(f, it) {
        if rd == rn && c <= 255 {
            return Some(Ins::N((0x3000 | sub << 11 | rd.n() << 8 | c) as u16));
        }
        if c <= 7 {
            return Some(Ins::N((0x1C00 | sub << 9 | c << 6 | rn.n() << 3 | rd.n()) as u16));
        }
    }
    None
}

fn dp_imm(op: Dp, f: Flags, it: bool, rd: Reg, rn: Reg, v: u32) -> Option<Ins> {
    if op == Dp::Add || op == Dp::Sub {
        if let Some(i) = addsub_imm16(op, f, it, rd, rn, v) {
            return Some(i);
        }
        // add #-c is sub #c (v != 0: the carry of add #0 and sub #0 differ)
        if v != 0 {
            let flip = if op == Dp::Add { Dp::Sub } else { Dp::Add };
            if let Some(i) = addsub_imm16(flip, f, it, rd, rn, v.wrapping_neg()) {
                return Some(i);
            }
        }
    }
    if op == Dp::Rsb && v == 0 && rd.low() && rn.low() && narrow_ok(f, it) {
        return Some(Ins::N((0x4240 | rn.n() << 3 | rd.n()) as u16));
    }
    let enc = |op: Dp, imm: u32| {
        Ins::W(0xF000_0000 | op.op() << 21 | sbit(f) | rn.n() << 16 | rd.n() << 8 | immfield(imm))
    };
    if let Some(imm) = t2_imm(v) {
        return Some(enc(op, imm));
    }
    if let Some((alt, c)) = op.alt(v) {
        if let Some(imm) = t2_imm(c) {
            return Some(enc(alt, imm));
        }
    }
    // addw/subw: a plain 12-bit immediate, no flags
    if (op == Dp::Add || op == Dp::Sub) && f != Flags::Set && rn != Reg::PC {
        let (w, c) = if v < 4096 {
            (op, v)
        } else if v.wrapping_neg() < 4096 {
            (if op == Dp::Add { Dp::Sub } else { Dp::Add }, v.wrapping_neg())
        } else {
            return None;
        };
        let base = if w == Dp::Add { 0xF200_0000 } else { 0xF2A0_0000 };
        return Some(Ins::W(base | rn.n() << 16 | rd.n() << 8 | immfield(c)));
    }
    None
}

/// `mov{s} rd, op2`. A shifted register operand is the shift instruction
/// (`mov rd, rm, lsl #3` is `lsl rd, rm, #3`).
pub fn mov(f: Flags, it: bool, rd: Reg, b: Op2) -> Option<Ins> {
    not_pc(rd);
    match b {
        Op2::Reg(rm, sh) if sh.is_none() && f != Flags::Set => not_pc(rm),
        Op2::Reg(rm, _) => {
            gp(rd);
            gp(rm)
        }
        Op2::Imm(_) => gp(rd),
    }
    match b {
        Op2::Imm(v) => {
            if rd.low() && v <= 255 && narrow_ok(f, it) {
                return Some(Ins::N((0x2000 | rd.n() << 8 | v) as u16));
            }
            if let Some(imm) = t2_imm(v) {
                return Some(Ins::W(0xF04F_0000 | sbit(f) | rd.n() << 8 | immfield(imm)));
            }
            if let Some(imm) = t2_imm(!v) {
                return Some(Ins::W(0xF06F_0000 | sbit(f) | rd.n() << 8 | immfield(imm)));
            }
            if f != Flags::Set && v <= 0xffff {
                return Some(movw(rd, v));
            }
            None
        }
        Op2::Reg(rm, sh) if sh.is_none() => {
            if f != Flags::Set {
                return Some(Ins::N((0x4600 | (rd.n() & 8) << 4 | rm.n() << 3 | (rd.n() & 7)) as u16));
            }
            // movs rd, rm is lsls rd, rm, #0 (UNPREDICTABLE in an IT block)
            if rd.low() && rm.low() && !it {
                return Some(Ins::N((rm.n() << 3 | rd.n()) as u16));
            }
            Some(Ins::W(0xEA4F_0000 | sbit(f) | rd.n() << 8 | rm.n()))
        }
        Op2::Reg(rm, sh) => shift(sh.kind, f, it, rd, rm, sh.amt),
    }
}

/// `mvn{s} rd, op2`.
pub fn mvn(f: Flags, it: bool, rd: Reg, b: Op2) -> Option<Ins> {
    gp(rd);
    if let Op2::Reg(rm, _) = b {
        gp(rm);
    }
    match b {
        Op2::Imm(v) => {
            if let Some(imm) = t2_imm(v) {
                return Some(Ins::W(0xF06F_0000 | sbit(f) | rd.n() << 8 | immfield(imm)));
            }
            mov(f, it, rd, Op2::Imm(!v))
        }
        Op2::Reg(rm, sh) => {
            if !shift_valid(sh) {
                return None;
            }
            if sh.is_none() && rd.low() && rm.low() && narrow_ok(f, it) {
                return Some(Ins::N((0x43C0 | rm.n() << 3 | rd.n()) as u16));
            }
            Some(Ins::W(0xEA6F_0000 | sbit(f) | shiftfield(sh) | rd.n() << 8 | rm.n()))
        }
    }
}

/// `cmp`/`cmn`/`tst`/`teq rn, op2`. These always set the flags, in an IT
/// block too.
pub fn test(op: Test, rn: Reg, b: Op2) -> Option<Ins> {
    not_pc(rn);
    debug_assert!(op == Test::Cmp || rn != Reg::SP, "sp in {:?}", op);
    if let Op2::Reg(rm, _) = b {
        gp(rm);
    }
    let (dpop, n16) = match op {
        Test::Tst => (0, Some(0x4200)),
        Test::Teq => (4, None),
        Test::Cmn => (8, Some(0x42C0)),
        Test::Cmp => (13, Some(0x4280)),
    };
    let wide = |dpop: u32, imm: u32| Ins::W(0xF010_0F00 | dpop << 21 | rn.n() << 16 | immfield(imm));
    match b {
        Op2::Imm(v) => {
            match op {
                Test::Cmp if rn.low() && v <= 255 => {
                    return Some(Ins::N((0x2800 | rn.n() << 8 | v) as u16));
                }
                Test::Cmn if rn.low() && v != 0 && v.wrapping_neg() <= 255 => {
                    return Some(Ins::N((0x2800 | rn.n() << 8 | v.wrapping_neg()) as u16));
                }
                _ => {}
            }
            if let Some(imm) = t2_imm(v) {
                return Some(wide(dpop, imm));
            }
            match op {
                Test::Cmp => t2_imm(v.wrapping_neg()).map(|imm| wide(8, imm)),
                Test::Cmn => t2_imm(v.wrapping_neg()).map(|imm| wide(13, imm)),
                _ => None,
            }
        }
        Op2::Reg(rm, sh) => {
            if !shift_valid(sh) {
                return None;
            }
            if sh.is_none() {
                if let Some(n16) = n16 {
                    if rn.low() && rm.low() {
                        return Some(Ins::N((n16 | rm.n() << 3 | rn.n()) as u16));
                    }
                }
                if op == Test::Cmp && rn != Reg::PC && rm != Reg::PC {
                    return Some(Ins::N((0x4500 | (rn.n() & 8) << 4 | rm.n() << 3 | (rn.n() & 7)) as u16));
                }
            }
            Some(Ins::W(0xEA10_0F00 | dpop << 21 | rn.n() << 16 | shiftfield(sh) | rm.n()))
        }
    }
}

/// `movw rd, #v` (v <= 0xffff).
pub fn movw(rd: Reg, v: u32) -> Ins {
    for r in [rd] {
        gp(r);
    }
    Ins::W(0xF240_0000 | rd.n() << 8 | imm16field(v))
}

/// `movt rd, #v` (v <= 0xffff).
pub fn movt(rd: Reg, v: u32) -> Ins {
    for r in [rd] {
        gp(r);
    }
    Ins::W(0xF2C0_0000 | rd.n() << 8 | imm16field(v))
}

/// `lsl`/`lsr`/`asr`/`ror{s} rd, rm, #n`. `lsl #0` is a move.
pub fn shift(kind: ShiftKind, f: Flags, it: bool, rd: Reg, rm: Reg, n: u8) -> Option<Ins> {
    for r in [rd, rm] {
        gp(r);
    }
    let sh = Shift { kind, amt: n };
    if !shift_valid(sh) {
        return None;
    }
    if sh.is_none() {
        return mov(f, it, rd, Op2::r(rm));
    }
    if kind != ShiftKind::Ror && rd.low() && rm.low() && narrow_ok(f, it) {
        let op = (kind as u32) << 11;
        return Some(Ins::N((op | ((n & 31) as u32) << 6 | rm.n() << 3 | rd.n()) as u16));
    }
    Some(Ins::W(0xEA4F_0000 | sbit(f) | shiftfield(sh) | rd.n() << 8 | rm.n()))
}

/// `lsl`/`lsr`/`asr`/`ror{s} rd, rn, rm` (shift by register).
pub fn shift_reg(kind: ShiftKind, f: Flags, it: bool, rd: Reg, rn: Reg, rm: Reg) -> Ins {
    for r in [rd, rn, rm] {
        gp(r);
    }
    if rd == rn && rd.low() && rm.low() && narrow_ok(f, it) {
        let op = match kind {
            ShiftKind::Lsl => 2,
            ShiftKind::Lsr => 3,
            ShiftKind::Asr => 4,
            ShiftKind::Ror => 7,
        };
        return Ins::N((0x4000 | op << 6 | rm.n() << 3 | rd.n()) as u16);
    }
    Ins::W(0xFA00_F000 | (kind as u32) << 21 | sbit(f) | rn.n() << 16 | rd.n() << 8 | rm.n())
}

// ---------------------------------------------------------------------------
// multiply and divide

/// `mul{s} rd, rn, rm`. There is no 32-bit `muls`: `Set` needs the 16-bit
/// form (low registers, rd one of the sources, outside an IT block).
pub fn mul(f: Flags, it: bool, rd: Reg, rn: Reg, rm: Reg) -> Option<Ins> {
    for r in [rd, rn, rm] {
        gp(r);
    }
    if rd.low() && rn.low() && rm.low() && narrow_ok(f, it) {
        if rd == rm {
            return Some(Ins::N((0x4340 | rn.n() << 3 | rd.n()) as u16));
        }
        if rd == rn {
            return Some(Ins::N((0x4340 | rm.n() << 3 | rd.n()) as u16));
        }
    }
    if f == Flags::Set {
        return None;
    }
    Some(Ins::W(0xFB00_F000 | rn.n() << 16 | rd.n() << 8 | rm.n()))
}

/// `mla rd, rn, rm, ra`: rd = ra + rn * rm.
pub fn mla(rd: Reg, rn: Reg, rm: Reg, ra: Reg) -> Ins {
    for r in [rd, rn, rm, ra] {
        gp(r);
    }
    Ins::W(0xFB00_0000 | rn.n() << 16 | ra.n() << 12 | rd.n() << 8 | rm.n())
}

/// `mls rd, rn, rm, ra`: rd = ra - rn * rm.
pub fn mls(rd: Reg, rn: Reg, rm: Reg, ra: Reg) -> Ins {
    for r in [rd, rn, rm, ra] {
        gp(r);
    }
    Ins::W(0xFB00_0010 | rn.n() << 16 | ra.n() << 12 | rd.n() << 8 | rm.n())
}

/// The 64-bit multiplies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mull {
    Smull,
    Umull,
    Smlal,
    Umlal,
}

/// `smull`/`umull`/`smlal`/`umlal rdlo, rdhi, rn, rm`.
pub fn mull(op: Mull, lo: Reg, hi: Reg, rn: Reg, rm: Reg) -> Ins {
    for r in [lo, hi, rn, rm] {
        gp(r);
    }
    let base = match op {
        Mull::Smull => 0xFB80_0000,
        Mull::Umull => 0xFBA0_0000,
        Mull::Smlal => 0xFBC0_0000,
        Mull::Umlal => 0xFBE0_0000,
    };
    Ins::W(base | rn.n() << 16 | lo.n() << 12 | hi.n() << 8 | rm.n())
}

/// `sdiv`/`udiv rd, rn, rm` (x / 0 is 0 on v7-M unless DIV_0_TRP is set).
pub fn div(signed: bool, rd: Reg, rn: Reg, rm: Reg) -> Ins {
    for r in [rd, rn, rm] {
        gp(r);
    }
    let base = if signed { 0xFB90_F0F0 } else { 0xFBB0_F0F0 };
    Ins::W(base | rn.n() << 16 | rd.n() << 8 | rm.n())
}

// ---------------------------------------------------------------------------
// loads and stores

/// `ldr{b,h,sb,sh}` (`load`) or `str{b,h}` of `rt` at `a`.
pub fn ldst(load: bool, m: Mem, rt: Reg, a: Addr) -> Option<Ins> {
    gp(rt);
    match a {
        Addr::Idx(rn, rm, _) => {
            not_pc(rn);
            gp(rm)
        }
        Addr::Off(rn, _) | Addr::Pre(rn, _) | Addr::Post(rn, _) => not_pc(rn),
    }
    let m = if !load && m.signed() {
        if m == Mem::Sb {
            Mem::B
        } else {
            Mem::H
        }
    } else {
        m
    };
    let l = load as u32;
    // 16-bit forms
    match a {
        Addr::Off(rn, off) if off >= 0 && !m.signed() => {
            let scale = 1i32 << m.size();
            if rt.low() && rn.low() && off % scale == 0 && off / scale <= 31 {
                let base = match m {
                    Mem::W => 0x6000,
                    Mem::B => 0x7000,
                    _ => 0x8000,
                };
                return Some(Ins::N((base | l << 11 | ((off / scale) as u32) << 6 | rn.n() << 3 | rt.n()) as u16));
            }
            if m == Mem::W && rn == Reg::SP && rt.low() && off % 4 == 0 && off <= 1020 {
                return Some(Ins::N((0x9000 | l << 11 | rt.n() << 8 | (off / 4) as u32) as u16));
            }
        }
        Addr::Idx(rn, rm, 0) if rt.low() && rn.low() && rm.low() => {
            let op = match (load, m) {
                (false, Mem::W) => 0,
                (false, Mem::H) => 1,
                (false, Mem::B) => 2,
                (true, Mem::Sb) => 3,
                (true, Mem::W) => 4,
                (true, Mem::H) => 5,
                (true, Mem::B) => 6,
                (true, Mem::Sh) => 7,
                _ => unreachable!(),
            };
            return Some(Ins::N((0x5000 | op << 9 | rm.n() << 6 | rn.n() << 3 | rt.n()) as u16));
        }
        _ => {}
    }
    let base = if m.signed() {
        0xF910_0000 | m.size() << 21
    } else {
        0xF800_0000 | m.size() << 21 | l << 20
    };
    // [rn, #imm8] with P/U/W
    let imm8 = |rn: Reg, off: i32, p: u32, w: u32| {
        if !(-255..=255).contains(&off) {
            return None;
        }
        let u = (off >= 0) as u32;
        Some(Ins::W(
            base | 0x800 | rn.n() << 16 | rt.n() << 12 | p << 10 | u << 9 | w << 8 | off.unsigned_abs(),
        ))
    };
    match a {
        Addr::Off(rn, off) => {
            if (0..=4095).contains(&off) {
                Some(Ins::W(base | 0x0080_0000 | rn.n() << 16 | rt.n() << 12 | off as u32))
            } else if off < 0 {
                imm8(rn, off, 1, 0)
            } else {
                None
            }
        }
        Addr::Pre(rn, off) => imm8(rn, off, 1, 1),
        Addr::Post(rn, off) => imm8(rn, off, 0, 1),
        Addr::Idx(rn, rm, sh) => {
            if sh > 3 {
                return None;
            }
            Some(Ins::W(base | rn.n() << 16 | rt.n() << 12 | (sh as u32) << 4 | rm.n()))
        }
    }
}

/// `ldrd`/`strd rt, rt2, a`: offsets are multiples of 4 in -1020..=1020;
/// there is no register-offset form.
pub fn ldst_d(load: bool, rt: Reg, rt2: Reg, a: Addr) -> Option<Ins> {
    gp(rt);
    gp(rt2);
    if let Addr::Off(rn, _) | Addr::Pre(rn, _) | Addr::Post(rn, _) = a {
        not_pc(rn);
    }
    let (rn, off, p, w) = match a {
        Addr::Off(rn, off) => (rn, off, 1, 0),
        Addr::Pre(rn, off) => (rn, off, 1, 1),
        Addr::Post(rn, off) => (rn, off, 0, 1),
        Addr::Idx(..) => return None,
    };
    if off % 4 != 0 || !(-1020..=1020).contains(&off) {
        return None;
    }
    let u = (off >= 0) as u32;
    Some(Ins::W(
        0xE840_0000
            | p << 24
            | u << 23
            | w << 21
            | (load as u32) << 20
            | rn.n() << 16
            | rt.n() << 12
            | rt2.n() << 8
            | off.unsigned_abs() / 4,
    ))
}

/// `ldm`/`stm` (increment after) or `ldmdb`/`stmdb` (`db`) of `list`
/// based at `rn`, with writeback (`wb`). A one-register list becomes the
/// equivalent `ldr`/`str`, as an assembler does.
pub fn ldstm(load: bool, db: bool, rn: Reg, list: u16, wb: bool) -> Option<Ins> {
    not_pc(rn);
    list_ok(load, list);
    if list == 0 {
        return None;
    }
    // one register: ldr/str, as an assembler does, unless ldm/stm is shorter
    let single = if list.count_ones() == 1 {
        let rt = Reg(list.trailing_zeros() as u8);
        let a = match (db, wb) {
            (false, false) => Addr::Off(rn, 0),
            (false, true) => Addr::Post(rn, 4),
            (true, false) => Addr::Off(rn, -4),
            (true, true) => Addr::Pre(rn, -4),
        };
        let i = ldst(load, Mem::W, rt, a);
        if let Some(Ins::N(_)) = i {
            return i;
        }
        Some(i)
    } else {
        None
    };
    let inlist = list & rn.bit() != 0;
    if !db && rn.low() && list & 0xff00 == 0 {
        if load && wb == !inlist {
            return Some(Ins::N(0xC800 | (rn.0 as u16) << 8 | list));
        }
        if !load && wb && !inlist {
            return Some(Ins::N(0xC000 | (rn.0 as u16) << 8 | list));
        }
    }
    if let Some(i) = single {
        return i;
    }
    let base = match (load, db) {
        (true, false) => 0xE890_0000,
        (false, false) => 0xE880_0000,
        (true, true) => 0xE910_0000,
        (false, true) => 0xE900_0000,
    };
    Some(Ins::W(base | (wb as u32) << 21 | rn.n() << 16 | list as u32))
}

/// `push {list}`.
pub fn push(list: u16) -> Option<Ins> {
    list_ok(false, list);
    if list == 0 {
        return None;
    }
    if list & !0x40ff == 0 {
        return Some(Ins::N(0xB400 | (list >> 14 & 1) << 8 | (list & 0xff)));
    }
    if list.count_ones() == 1 {
        return Some(Ins::W(0xF84D_0D04 | (list.trailing_zeros()) << 12));
    }
    Some(Ins::W(0xE92D_0000 | list as u32))
}

/// `pop {list}`.
pub fn pop(list: u16) -> Option<Ins> {
    list_ok(true, list);
    if list == 0 {
        return None;
    }
    if list & !0x80ff == 0 {
        return Some(Ins::N(0xBC00 | (list >> 15 & 1) << 8 | (list & 0xff)));
    }
    if list.count_ones() == 1 {
        return Some(Ins::W(0xF85D_0B04 | (list.trailing_zeros()) << 12));
    }
    Some(Ins::W(0xE8BD_0000 | list as u32))
}

// ---------------------------------------------------------------------------
// branches and control

/// Does `b<c>` reach `off` in 16 bits?
pub fn b16_ok(c: Cond, off: i32) -> bool {
    off & 1 == 0
        && if c == Cond::Al {
            (-2048..=2046).contains(&off)
        } else {
            (-256..=254).contains(&off)
        }
}

/// Does `b<c>.w` reach `off`?
pub fn b32_ok(c: Cond, off: i32) -> bool {
    off & 1 == 0
        && if c == Cond::Al {
            (-(1 << 24)..(1 << 24)).contains(&off)
        } else {
            (-(1 << 20)..(1 << 20)).contains(&off)
        }
}

/// The 16-bit `b<c>` (`c` may be `Al`). The offset must fit ([`b16_ok`]).
pub fn b16(c: Cond, off: i32) -> Ins {
    let o = (off >> 1) as u32;
    if c == Cond::Al {
        Ins::N((0xE000 | (o & 0x7ff)) as u16)
    } else {
        Ins::N((0xD000 | c.n() << 8 | (o & 0xff)) as u16)
    }
}

/// The 32-bit `b<c>.w` (`c` may be `Al`). The offset must fit ([`b32_ok`]).
pub fn b32(c: Cond, off: i32) -> Ins {
    let x = off as u32;
    let imm11 = (x >> 1) & 0x7ff;
    if c == Cond::Al {
        return bl_like(0xF000_9000, off);
    }
    let imm6 = (x >> 12) & 0x3f;
    let j1 = (x >> 18) & 1;
    let j2 = (x >> 19) & 1;
    let s = (x >> 20) & 1;
    Ins::W(0xF000_8000 | s << 26 | c.n() << 22 | imm6 << 16 | j1 << 13 | j2 << 11 | imm11)
}

fn bl_like(base: u32, off: i32) -> Ins {
    let x = off as u32;
    let imm11 = (x >> 1) & 0x7ff;
    let imm10 = (x >> 12) & 0x3ff;
    let i2 = (x >> 22) & 1;
    let i1 = (x >> 23) & 1;
    let s = (x >> 24) & 1;
    let j1 = (!(i1 ^ s)) & 1;
    let j2 = (!(i2 ^ s)) & 1;
    Ins::W(base | s << 26 | imm10 << 16 | j1 << 13 | j2 << 11 | imm11)
}

/// `bl` to `off` (±16 MiB).
pub fn bl(off: i32) -> Ins {
    bl_like(0xF000_D000, off)
}

/// Does `cbz`/`cbnz` reach `off`? (forward only: 0..=126)
pub fn cbz_ok(off: i32) -> bool {
    off & 1 == 0 && (0..=126).contains(&off)
}

/// `cbz` (`nz` false) or `cbnz rn, off` (rn low, [`cbz_ok`]).
pub fn cbz(nz: bool, rn: Reg, off: i32) -> Ins {
    debug_assert!(rn.low(), "cbz of a high register");
    let o = off as u32;
    Ins::N((0xB100 | (nz as u32) << 11 | (o >> 6 & 1) << 9 | (o >> 1 & 0x1f) << 3 | rn.n()) as u16)
}

pub fn bx(rm: Reg) -> Ins {
    Ins::N((0x4700 | rm.n() << 3) as u16)
}

pub fn blx(rm: Reg) -> Ins {
    not_pc(rm);
    Ins::N((0x4780 | rm.n() << 3) as u16)
}

/// `tbb [rn, rm]` or `tbh [rn, rm, lsl #1]` (`half`).
pub fn tb(half: bool, rn: Reg, rm: Reg) -> Ins {
    debug_assert!(rn != Reg::SP, "tbb/tbh based on sp");
    gp(rm);
    Ins::W(0xE8D0_F000 | rn.n() << 16 | (half as u32) << 4 | rm.n())
}

/// `it<x><y><z> first`: `then[i]` says whether instruction i + 2 of the
/// block runs on `first` (t) or its inverse (e). At most 3 entries;
/// `first` is not `Al`.
pub fn it(first: Cond, then: &[bool]) -> Ins {
    let fc0 = first.n() & 1;
    let mut mask = 0;
    for (i, &t) in then.iter().enumerate() {
        let bit = if t { fc0 } else { fc0 ^ 1 };
        mask |= bit << (3 - i);
    }
    mask |= 1 << (3 - then.len());
    Ins::N((0xBF00 | first.n() << 4 | mask) as u16)
}

/// `sxth`/`sxtb`/`uxth`/`uxtb rd, rm, ror #rot` (rot 0, 8, 16, 24).
pub fn ext(op: Ext, rd: Reg, rm: Reg, rot: u8) -> Option<Ins> {
    for r in [rd, rm] {
        gp(r);
    }
    if rot % 8 != 0 || rot > 24 {
        return None;
    }
    let (n16, w) = match op {
        Ext::Sxth => (0xB200, 0xFA0F_F080),
        Ext::Uxth => (0xB280, 0xFA1F_F080),
        Ext::Sxtb => (0xB240, 0xFA4F_F080),
        Ext::Uxtb => (0xB2C0, 0xFA5F_F080),
    };
    if rot == 0 && rd.low() && rm.low() {
        return Some(Ins::N((n16 | rm.n() << 3 | rd.n()) as u16));
    }
    Some(Ins::W(w | rd.n() << 8 | ((rot / 8) as u32) << 4 | rm.n()))
}

pub fn clz(rd: Reg, rm: Reg) -> Ins {
    for r in [rd, rm] {
        gp(r);
    }
    Ins::W(0xFAB0_F080 | rm.n() << 16 | rd.n() << 8 | rm.n())
}

pub fn nop() -> Ins {
    Ins::N(0xBF00)
}

pub fn nop_w() -> Ins {
    Ins::W(0xF3AF_8000)
}

/// `udf #imm`: 16-bit for imm <= 255, else `udf.w` (imm <= 0xffff).
pub fn udf(imm: u32) -> Ins {
    if imm <= 255 {
        Ins::N((0xDE00 | imm) as u16)
    } else {
        Ins::W(0xF7F0_A000 | (imm >> 12 & 0xf) << 16 | (imm & 0xfff))
    }
}
