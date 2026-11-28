//! The Thumb-2 (ARMv7-M) encoder and assembler buffer. Owner: the backend workstream.
//!
//! - [`enc`]: pure encoding functions. Each takes operands and returns the
//!   shortest valid encoding as an [`Ins`], or `None` when the operands
//!   have no encoding (an immediate that doesn't fit, an addressing mode
//!   the instruction lacks).
//! - [`asm::Asm`]: one function's code. It tracks IT blocks, labels,
//!   branches (relaxed: they start short and grow until stable),
//!   `tbb`/`tbh` tables and relocations, and produces a [`asm::Code`].

pub mod asm;
pub mod enc;
pub mod frame;

#[cfg(test)]
mod tests;

/// A core register r0-r15.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Reg(pub u8);

impl Reg {
    pub const R0: Reg = Reg(0);
    pub const R1: Reg = Reg(1);
    pub const R2: Reg = Reg(2);
    pub const R3: Reg = Reg(3);
    pub const R4: Reg = Reg(4);
    pub const R5: Reg = Reg(5);
    pub const R6: Reg = Reg(6);
    pub const R7: Reg = Reg(7);
    pub const R8: Reg = Reg(8);
    pub const R9: Reg = Reg(9);
    pub const R10: Reg = Reg(10);
    pub const R11: Reg = Reg(11);
    pub const R12: Reg = Reg(12);
    pub const SP: Reg = Reg(13);
    pub const LR: Reg = Reg(14);
    pub const PC: Reg = Reg(15);

    /// r0-r7: the registers most 16-bit encodings can name.
    #[inline]
    pub fn low(self) -> bool {
        self.0 < 8
    }

    #[inline]
    pub(crate) fn n(self) -> u32 {
        self.0 as u32
    }

    /// The bit for this register in an `ldm`/`stm`/`push`/`pop` list.
    #[inline]
    pub fn bit(self) -> u16 {
        1 << self.0
    }
}

/// A condition code, in encoding order. `Al` (always) is only used by
/// the branch helpers, never in an IT block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Cond {
    Eq = 0,
    Ne,
    /// carry set / unsigned >=
    Hs,
    /// carry clear / unsigned <
    Lo,
    Mi,
    Pl,
    Vs,
    Vc,
    Hi,
    Ls,
    Ge,
    Lt,
    Gt,
    Le,
    Al,
}

impl Cond {
    pub(crate) const ALL: [Cond; 15] = [
        Cond::Eq,
        Cond::Ne,
        Cond::Hs,
        Cond::Lo,
        Cond::Mi,
        Cond::Pl,
        Cond::Vs,
        Cond::Vc,
        Cond::Hi,
        Cond::Ls,
        Cond::Ge,
        Cond::Lt,
        Cond::Gt,
        Cond::Le,
        Cond::Al,
    ];

    /// The opposite condition (`Al` has none and stays `Al`).
    pub fn invert(self) -> Cond {
        if self == Cond::Al {
            self
        } else {
            Cond::ALL[(self as usize) ^ 1]
        }
    }

    #[inline]
    pub(crate) fn n(self) -> u32 {
        self as u32
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum ShiftKind {
    Lsl = 0,
    Lsr = 1,
    Asr = 2,
    Ror = 3,
}

/// A constant shift applied to a register operand. Amounts: `lsl` 0-31,
/// `lsr`/`asr` 1-32, `ror` 1-31 (`ror #0` would be `rrx`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shift {
    pub kind: ShiftKind,
    pub amt: u8,
}

impl Shift {
    pub const NONE: Shift = Shift { kind: ShiftKind::Lsl, amt: 0 };

    pub fn is_none(self) -> bool {
        self.kind == ShiftKind::Lsl && self.amt == 0
    }
}

/// The flexible second operand of a data-processing instruction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op2 {
    Imm(u32),
    Reg(Reg, Shift),
}

impl Op2 {
    /// A plain register operand.
    pub fn r(r: Reg) -> Op2 {
        Op2::Reg(r, Shift::NONE)
    }
}

/// What an instruction may do to the flags. The 16-bit data-processing
/// encodings set the flags outside an IT block and leave them alone
/// inside one, so `Any` (the usual case for the code generator) lets the
/// encoder pick the 16-bit form wherever the registers allow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flags {
    /// Must set N, Z, C, V (the `s` suffix).
    Set,
    /// Must leave the flags unchanged.
    Keep,
    /// The flags are dead: either.
    Any,
}

/// One encoded instruction. `W` holds the first halfword in bits 31:16,
/// as the ARM ARM writes 32-bit encodings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ins {
    N(u16),
    W(u32),
}

impl Ins {
    pub fn len(self) -> u32 {
        match self {
            Ins::N(_) => 2,
            Ins::W(_) => 4,
        }
    }

    pub fn put(self, out: &mut alloc::vec::Vec<u8>) {
        match self {
            Ins::N(h) => out.extend_from_slice(&h.to_le_bytes()),
            Ins::W(w) => {
                out.extend_from_slice(&((w >> 16) as u16).to_le_bytes());
                out.extend_from_slice(&(w as u16).to_le_bytes());
            }
        }
    }
}
