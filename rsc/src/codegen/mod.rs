//! Machine code. Owner: the backend workstream (rsc/README.md).
//!
//! Three layers, each usable on its own:
//!
//! - [`thumb::enc`]: Thumb-2 (ARMv7-M) encodings. Each function returns
//!   the shortest valid [`thumb::Ins`] or `None`.
//! - [`thumb::asm::Asm`]: one function's code: IT-block tracking, labels,
//!   relaxed branches, `tbb`/`tbh` tables, symbol fixups.
//!   [`thumb::frame`] has the AAPCS prologue and epilogue.
//! - [`elf::Obj`]: the relocatable object, which tcc links.
//!
//! # How phase 2 drives it
//!
//! The IR-to-LIR lowering and register allocator work on one function
//! instance at a time (plan 3.3). For each object:
//!
//! 1. `let mut obj = Obj::new(store)` ([`elf::Obj::in_memory`] for now;
//!    a scratch-file [`elf::TextStore`] later, plan 4.1). Declare each
//!    symbol once with [`elf::Obj::declare`] and keep the [`Sym`] in the
//!    instance table: functions and statics of this crate (`Bind::Local`
//!    unless exported; `main` and `extern "C"` items are `Global`), and
//!    every external (`puts`, `rs_panic_bounds`, `__aeabi_ldivmod`) as an
//!    undefined `Global`. A symbol may be used before it is defined.
//! 2. Constants: [`elf::Obj::define_data`] in `Sec::Rodata` (string
//!    bytes, vtables, `&LOC` panic locations; an empty name is fine) or
//!    `Sec::Data`/`Sec::Bss` for statics. A pointer word in data is
//!    [`elf::Obj::put_ptr`] (`R_ARM_ABS32`; a function's address keeps its
//!    Thumb bit, which vtables and fn pointers rely on).
//! 3. Per function: `let mut a = Asm::new()`, then after register
//!    allocation `let f = Frame::new(saved, locals, out, calls)`:
//!    `f.prologue(&mut a)`, the blocks, `f.epilogue(&mut a)` at each
//!    return, then the cold blocks, then
//!    `obj.define_fn(sym, a.finish(), 2)`.
//! 4. [`elf::Obj::write`] (or `to_vec`) once every function is in.
//!
//! ## Instructions
//!
//! The `Asm` methods mirror [`thumb::enc`] and pick the 16-bit form
//! whenever the registers and the flags allow. Pass [`thumb::Flags::Any`]
//! wherever the flags are dead (most places: that is what unlocks the
//! 16-bit `adds`/`movs`/`ands` forms outside IT blocks), `Keep` between a
//! compare and the branch or IT block that reads it, `Set` for the
//! overflow-checked `adds`/`subs` and for compares folded into arithmetic.
//!
//! Methods that take an immediate or an offset return `false` and emit
//! nothing when it has no encoding. Instruction selection asks first:
//! [`thumb::enc::dp_imm_ok`], [`thumb::enc::test_imm_ok`],
//! [`thumb::enc::off_ok`]; otherwise it materializes the constant with
//! [`thumb::asm::Asm::mov32`] (one instruction or `movw`+`movt`; there
//! are no literal pools, plan 3.3 item 5) into a scratch register. The
//! encoder already folds the equivalent forms: `add #-c` is `sub #c`,
//! `and #c` is `bic #~c`, `cmp #-c` is `cmn #c`, `addw`/`subw` for
//! 12-bit constants, and so on. After a flag-setting logical operation
//! with an immediate only N and Z are meaningful.
//!
//! Register operands are checked with `debug_assert!` (see
//! [`thumb::enc`]): `pc` is never a data operand, and `sp` appears only in
//! `add`/`sub`/`mov`/`cmp` and as a load/store base.
//!
//! ## Control flow
//!
//! Every block gets a [`thumb::asm::Label`] (`a.label()`, `a.bind(l)`
//! where the block starts). Terminators are [`thumb::asm::Asm::b`],
//! `bcond`, `cbz` (low register, `nz` for `cbnz`). Emit them freely: a
//! branch to the very next instruction takes no bytes, and each branch
//! starts in its 16-bit form and grows only if its target is out of
//! reach (`b<c>` beyond ±1 MiB becomes `b<!c>` over a `b.w`; `cbz` that
//! is backward or beyond 126 bytes becomes `cb!z` over a `b`). The
//! relaxed forms use no register and leave the flags alone. Label
//! branches can't sit in an IT block; IT blocks
//! ([`thumb::asm::Asm::it`]) are for short conditional moves (`it ge;
//! movge r0, r1`), and a conditional instruction inside one is written
//! as the plain instruction (the `Asm` knows it is in a block).
//!
//! A dense `SwitchInt` is `cmp idx, #n; bhs default` (or `bcond(Hs, ..)`)
//! then [`thumb::asm::Asm::table`]`(idx, &targets)`: `tbb [pc, idx]`, or
//! `tbh` when a byte offset doesn't reach. Targets behind the table, or
//! too far, go through a `b.w` trampoline after it. The table is marked
//! as data (`$d`) in the object.
//!
//! ## Calls and relocations (AAPCS, soft-float; plan 3.4)
//!
//! - Arguments in r0-r3, then the outgoing area at `[sp, #0]`, `[sp, #4]`,
//!   ... (sized by `Frame::new`'s `out`). 64-bit values (`i64`, `f64`)
//!   take an even/odd pair (r0:r1 or r2:r3, skipping r1 or r3) or an
//!   8-aligned stack slot. `&[T]`/`&str` take two words.
//! - Results in r0, or r0:r1 for 64-bit scalars and the two-word values
//!   Rust-to-Rust calls return (fat pointers, `(u32, bool)`). An
//!   `extern "C"` composite over 4 bytes comes back through a hidden
//!   pointer the caller passes in r0.
//! - r0-r3, r12 and lr are clobbered by calls; r4-r11 are callee-saved
//!   (the allocator puts call-crossing values there, and `Frame::new`
//!   gets the set it used); `sp` is 8-aligned at every call.
//! - Direct call: [`thumb::asm::Asm::bl`] (`R_ARM_THM_CALL`). Tail call:
//!   `f.epilogue_tail(&mut a)` then `b_sym` (`R_ARM_THM_JUMP24`), or
//!   `bcond_sym` for a conditional one (`R_ARM_THM_JUMP19`). Indirect
//!   calls (fn pointers, vtable slots): load the address, `blx reg`.
//! - An address: [`thumb::asm::Asm::mov_addr`] (`movw`/`movt` with
//!   `R_ARM_THM_MOVW_ABS_NC`/`MOVT_ABS`). The addend is a signed 16-bit
//!   value in the instructions and anything larger is refused, so every
//!   constant (string literal, panic `loc` record, vtable) gets its own
//!   local symbol.
//! - Calls to functions already defined in the object are resolved by
//!   `define_fn`; the rest become relocations. Only the relocation types
//!   in [`Rel`] are emitted: those the patched tcc linker handles
//!   (`tcc/patches/0008-*`).
//!
//! ## Frames
//!
//! See [`thumb::frame`]: `push {r4.., lr}`, `sub sp, #size`; all slots
//! are `sp`-relative (no frame pointer, frames have a fixed size), with
//! the outgoing arguments at the bottom and the most used slots next so
//! that 16-bit `ldr/str rt, [sp, #imm]` (up to 1020) reaches them. The
//! epilogue is `add sp, #size; pop {r4.., pc}`; a leaf without saved
//! registers or locals has no frame and returns with `bx lr`. There is
//! no unwinding, so no `.ARM.exidx`.
//!
//! ## Cold blocks
//!
//! Panics (overflow, bounds, division by zero, `unwrap` on `None`) branch
//! forward to a cold block placed after the function's last hot block:
//! `adds r0, r1, r2; bvs ovf` keeps 4 bytes on the hot path, and `ovf:`
//! at the end sets up the arguments (`mov_addr r0, LOC`) and calls
//! `bl rs_panic_overflow`, which doesn't return, so no epilogue follows.
//! Collect the cold blocks during lowering, emit them after the body,
//! and share one per (panic kind, location, arguments). The branch to a
//! cold block grows to `b<c>.w` by itself in a long function.

pub mod elf;
pub mod layout;
pub mod lower;
pub mod regalloc;
pub mod thumb;

#[cfg(test)]
pub(crate) mod irb;
#[cfg(test)]
pub(crate) use lower_tests::programs as test_programs;
#[cfg(test)]
mod lower_tests;
#[cfg(test)]
mod testutil;
#[cfg(test)]
mod tests;

/// A symbol of the object being written ([`elf::Obj::declare`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Sym(pub u32);

/// The relocation types `rsc` emits: only those the patched tcc linker
/// handles (`tcc/patches/0008-*`). All are REL: the addend is in place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Rel {
    /// `bl sym`
    Call,
    /// `b.w sym` (tail call)
    Jump24,
    /// `b<cond>.w sym`
    Jump19,
    /// `movw rd, #:lower16:sym`
    MovwAbs,
    /// `movt rd, #:upper16:sym`
    MovtAbs,
    /// a data word holding `sym`'s address
    Abs32,
}

impl Rel {
    pub fn elf_type(self) -> u32 {
        match self {
            Rel::Abs32 => 2,
            Rel::Call => 10,
            Rel::Jump24 => 30,
            Rel::MovwAbs => 47,
            Rel::MovtAbs => 48,
            Rel::Jump19 => 51,
        }
    }
}
