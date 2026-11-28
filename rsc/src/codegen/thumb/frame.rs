//! AAPCS (soft-float) stack frames: prologue, epilogue, slot offsets.
//!
//! ```text
//!   caller's outgoing stack args       [sp + size + 4*npushed + 4*k]
//!   pushed: callee-saved regs, lr      (push {r4.., lr})
//!   locals and spill slots             [sp + out .. sp + size)
//!   outgoing stack args of our calls   [sp + 0 .. sp + out)
//! sp ->
//! ```
//!
//! Everything is addressed from `sp`: frames have a fixed size (no
//! alloca), so no frame pointer is needed, and the 16-bit
//! `ldr/str rt, [sp, #imm]` reaches the first 1020 bytes. `sp` stays
//! 8-byte aligned at every call (the AAPCS rule at public interfaces).

use super::asm::Asm;
use super::enc::{self, Dp};
use super::{Flags, Op2, Reg};

/// One function's frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame {
    /// registers pushed by the prologue (callee-saved r4-r11 in use,
    /// plus lr); 0 for a leaf with no frame
    pub pushed: u16,
    /// bytes below the pushed registers: outgoing args, locals, spills,
    /// padding to 8
    pub size: u32,
}

impl Frame {
    /// `saved`: the callee-saved registers the function uses (r4-r11);
    /// `locals`: bytes of locals and spill slots; `out`: bytes of
    /// outgoing stack arguments (calls with more than 4 argument words);
    /// `calls`: whether the function calls anything.
    pub fn new(saved: u16, locals: u32, out: u32, calls: bool) -> Frame {
        debug_assert!(saved & !0x0ff0 == 0, "only r4-r11 are callee-saved");
        let mut size = (locals + out + 3) & !3;
        if saved == 0 && size == 0 && !calls {
            return Frame { pushed: 0, size: 0 };
        }
        let pushed = saved | Reg::LR.bit();
        if (pushed.count_ones() * 4 + size) % 8 != 0 {
            size += 4;
        }
        Frame { pushed, size }
    }

    /// The offset from `sp` (after the prologue) of incoming stack
    /// argument word `k` (argument words 4, 5, ...: k = 0, 1, ...).
    pub fn incoming(&self, k: u32) -> u32 {
        self.size + 4 * self.pushed.count_ones() + 4 * k
    }

    pub fn prologue(&self, a: &mut Asm) {
        if self.pushed != 0 {
            a.push(self.pushed);
        }
        add_sp(a, -(self.size as i32));
    }

    /// Restore and return (`pop {.., pc}`, or `bx lr` for a leaf).
    pub fn epilogue(&self, a: &mut Asm) {
        add_sp(a, self.size as i32);
        if self.pushed == 0 {
            a.bx(Reg::LR);
        } else {
            a.pop(self.pushed & !Reg::LR.bit() | Reg::PC.bit());
        }
    }

    /// Restore without returning, before a tail call (`b.w f`): lr gets
    /// the caller's return address back. Stack arguments can't be
    /// passed this way.
    pub fn epilogue_tail(&self, a: &mut Asm) {
        add_sp(a, self.size as i32);
        if self.pushed != 0 {
            a.pop(self.pushed);
        }
    }
}

/// `sp += delta` with the shortest sequence: `add/sub sp, #imm7*4`,
/// `add/sub.w sp, sp, #imm` (modified immediate) or `addw/subw`, else
/// `movw/movt r12, #delta; add sp, r12` (r12 is the intra-procedure
/// scratch register).
pub fn add_sp(a: &mut Asm, delta: i32) {
    if delta == 0 {
        return;
    }
    let (op, v) = if delta > 0 { (Dp::Add, delta as u32) } else { (Dp::Sub, delta.unsigned_abs()) };
    if enc::dp(op, Flags::Keep, false, Reg::SP, Reg::SP, Op2::Imm(v)).is_some() {
        a.dp(op, Flags::Keep, Reg::SP, Reg::SP, Op2::Imm(v));
    } else {
        // add sp, r12 has a 16-bit form; sub sp, sp, r12 doesn't
        a.mov32(Flags::Keep, Reg::R12, delta as u32);
        a.dp(Dp::Add, Flags::Keep, Reg::SP, Reg::SP, Op2::r(Reg::R12));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn code(f: impl FnOnce(&mut Asm)) -> Vec<u8> {
        let mut a = Asm::new();
        f(&mut a);
        a.finish().bytes
    }

    #[test]
    fn frames() {
        // a leaf: nothing, bx lr
        let f = Frame::new(0, 0, 0, false);
        assert_eq!(f, Frame { pushed: 0, size: 0 });
        assert_eq!(code(|a| f.epilogue(a)), [0x70, 0x47]);
        // push {r4, lr}: 8 bytes, aligned, no sub
        let f = Frame::new(Reg::R4.bit(), 0, 0, true);
        assert_eq!(f.size, 0);
        assert_eq!(code(|a| f.prologue(a)), [0x10, 0xb5]);
        assert_eq!(code(|a| f.epilogue(a)), [0x10, 0xbd]);
        // push {lr} + 12 bytes of locals: 16
        let f = Frame::new(0, 12, 0, true);
        assert_eq!(f.size, 12);
        assert_eq!(f.incoming(0), 16);
        assert_eq!(code(|a| f.prologue(a)), [0x00, 0xb5, 0x83, 0xb0]);
        // push {r4, r5, r8, lr}, 6 bytes of locals -> 8
        let f = Frame::new(0x0130, 6, 0, true);
        assert_eq!(f.size, 8);
        assert_eq!((4 * f.pushed.count_ones() + f.size) % 8, 0);
        // big frames
        assert_eq!(code(|a| add_sp(a, -4096)).len(), 4); // sub.w sp, sp, #4096
        assert_eq!(code(|a| add_sp(a, -4092)).len(), 4); // subw
        assert_eq!(code(|a| add_sp(a, -0x12344)).len(), 4 + 4 + 2); // movw/movt r12; add sp, r12
        assert_eq!(code(|a| add_sp(a, 0x12344)).len(), 4 + 4 + 2);
    }
}
