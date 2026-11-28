//! IR to Thumb-2: lowering v0 (plan 3.3, 3.4). Owner: workstream F.
//!
//! [`compile`] turns the crate's IR bodies into one relocatable object.
//!
//! # Lowering
//!
//! Each statement loads what it reads into registers, computes, and
//! stores. Scalar locals of at most 4 bytes whose address is never taken
//! live in r4-r11, allocated by linear scan ([`crate::codegen::regalloc`]);
//! the rest, and all of them with `-Z regalloc=off` (lowering v0), live
//! in frame slots. Operands in registers are used where they are and
//! results are computed straight into their register. Scratch, inside
//! one statement:
//!
//! | | |
//! |---|---|
//! | r0-r3 | operand values; call arguments and results |
//! | r0 | a source's address (the register being loaded); memory copies |
//! | r2 | a destination's address; r3 the overflow flag of an unfused `CheckedBinOp` |
//! | r12, lr | index and constant scratch while computing an address |
//!
//! A function pushes the callee-saved registers it was given, and lr.
//! Slots are `sp`-relative above the outgoing argument area (and a
//! scratch area for unaligned aggregate arguments), 4-aligned (8 for
//! 8-aligned types) and word-rounded, so a whole local can be moved as
//! words; a place inside one is accessed with its own size and
//! alignment. Values in registers are normalized: narrow signed
//! integers sign-extended, unsigned ones zero-extended, so 32-bit
//! compares and arithmetic work on them; stores truncate.
//!
//! Before lowering, `t = CheckedOp(a, b); assert(!t.1) -> B` whose B
//! starts `z = t.0` (and has no other predecessor) is rewritten to
//! compute straight into z, and `t = a < b; switchInt(t)` becomes `cmp`
//! and a branch.
//!
//! # Checks
//!
//! A `CheckedBinOp` that is the last statement of its block, followed by
//! an `Assert` on its flag, becomes `adds`/`subs` + `bvs`/`bcs`/`bcc`,
//! `smull`/`umull` + compare, or the 32-bit operation and a range check
//! for 8- and 16-bit types, with a branch to a cold block that calls
//! `rs_panic_overflow`. Likewise an integer comparison followed by an
//! `Assert` on it is `cmp` + `b<cond>`; a bounds check (`Lt(index, len)`
//! with `AssertKind::Bounds`) is `cmp r0, r1; bhs` with the index and
//! length already where `rs_panic_bounds` wants them. Cold blocks follow
//! the function's hot code, one per (kind, location), and build their
//! `rs_loc` record from the terminator's span. A fused check stores the
//! flag only when the assert reads it with `Copy` (the value is then
//! known: it didn't panic).
//!
//! # Calls (AAPCS, soft-float)
//!
//! Every argument is a sequence of words (none for a zero-sized one):
//! registers r0-r3 in order, 8-aligned values (`i64`, `u64`, `f64`, and
//! aggregates holding them) at an even register or an 8-aligned stack
//! offset, a composite split between r3 and the stack when it doesn't
//! fit, as AAPCS has it. Fat pointers are 4-aligned composites. Results:
//! up to 4 bytes in r0; up to 8 in r0:r1 for Rust functions, and for an
//! extern function only when it is a scalar; anything larger through a
//! pointer the caller passes in r0. Aggregates are passed by value as
//! words in both conventions.

use alloc::string::String;
use alloc::vec::Vec;

use crate::codegen::elf::{Bind, Obj, Sec};
use crate::codegen::layout::{Class, Layouts};
use crate::codegen::regalloc::{addressed, allocate, stmt_events, successors, term_events, Ev};
use crate::codegen::thumb::asm::{Asm, Label};
use crate::codegen::thumb::enc::{self, Addr, Dp, Ext, Mem, Mull, Test};
use crate::codegen::thumb::frame::Frame;
use crate::codegen::thumb::{Cond, Flags, Op2, Reg, Shift, ShiftKind};
use crate::codegen::Sym;
use crate::diag::FileId;
use crate::ir::*;
use crate::syntax::ast::Sp;
use crate::ty::{DataDef, FloatTy, FnId, FnKind, IntTy, TyId, TyKind, Tcx};

mod isel;
mod lir;

type R<T> = Result<T, String>;

const R0: Reg = Reg::R0;
const R1: Reg = Reg::R1;
const R2: Reg = Reg::R2;
const R3: Reg = Reg::R3;
const R4: Reg = Reg::R4;
const R5: Reg = Reg::R5;
const R6: Reg = Reg::R6;
const R7: Reg = Reg::R7;
const R12: Reg = Reg::R12;
const LR: Reg = Reg::LR;
const SP: Reg = Reg::SP;
const ANY: Flags = Flags::Any;

/// Copies of more bytes than this call memcpy.
const INLINE_COPY: u32 = 64;

// rs_panic_overflow kinds (rsrt.h)
const OV_ADD: u32 = 0;
const OV_SUB: u32 = 1;
const OV_MUL: u32 = 2;
const OV_NEG: u32 = 3;
const OV_SHL: u32 = 4;
const OV_SHR: u32 = 5;
const OV_DIV: u32 = 6;
const OV_REM: u32 = 7;
const OV_DIV_ZERO: u32 = 8;
const OV_REM_ZERO: u32 = 9;

fn err(what: &str) -> String {
    let mut s = String::from("codegen: ");
    s.push_str(what);
    s
}

/// What codegen needs to know about a type, copied out of its layout.
#[derive(Clone, Copy, Debug)]
struct L {
    size: u32,
    align: u32,
    class: Class,
    float: Option<FloatTy>,
    tag: Option<(u8, bool)>,
    elem: Option<(TyId, u32)>,
}

impl L {
    fn words(&self) -> u32 {
        (self.size + 3) / 4
    }
    fn zst(&self) -> bool {
        self.size == 0 && self.class != Class::Unsized
    }
    /// Scalar or pair: moved through registers.
    fn in_regs(&self) -> bool {
        matches!(self.class, Class::Int { .. } | Class::Pair)
    }
    fn signed(&self) -> bool {
        matches!(self.class, Class::Int { signed: true, .. })
    }
}

/// Where one word of an argument goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WLoc {
    Reg(u8),
    /// byte offset in the outgoing (or incoming) argument area
    Stack(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ret {
    None,
    /// in r0 (1) or r0:r1 (2)
    Regs(u32),
    /// through a pointer in r0
    Indirect,
}

struct Abi {
    args: Vec<Vec<WLoc>>,
    ret: Ret,
    /// bytes of stack arguments
    stack: u32,
}

/// The crate being compiled: the object and its symbols.
struct Cx<'t> {
    tcx: &'t mut Tcx,
    lay: Layouts,
    obj: Obj,
    srcs: &'t [&'t [u8]],
    fns: Vec<Sym>,
    data: Vec<Sym>,
    /// external symbols by name (runtime, libgcc, libc)
    ext: Vec<(String, Sym)>,
    files: Vec<Option<Sym>>,
    locs: Vec<((u32, u32, u32), Sym)>,
}

impl<'t> Cx<'t> {
    fn l(&mut self, t: TyId) -> L {
        let l = self.lay.of(self.tcx, t);
        L { size: l.size, align: l.align, class: l.class, float: l.float, tag: l.tag, elem: l.elem }
    }

    fn ext(&mut self, name: &str) -> Sym {
        if let Some(&(_, s)) = self.ext.iter().find(|(n, _)| n == name) {
            return s;
        }
        let s = self.obj.declare(name.as_bytes(), Bind::Global);
        self.ext.push((String::from(name), s));
        s
    }

    fn file_sym(&mut self, f: FileId) -> Sym {
        let i = f.0 as usize;
        if self.files.len() <= i {
            self.files.resize(i + 1, None);
        }
        if let Some(s) = self.files[i] {
            return s;
        }
        let s = self.obj.declare(b"", Bind::Local);
        let name = self.tcx.files.get(i).map(|f| f.name.clone()).unwrap_or_default();
        self.obj.define_data(s, Sec::Rodata, name.as_bytes(), 1);
        self.files[i] = Some(s);
        s
    }

    /// An `rs_loc` record: 16 bytes, {file, file_len, line, col}.
    fn loc(&mut self, f: FileId, line: u32, col: u32) -> Sym {
        let key = (f.0, line, col);
        if let Some(&(_, s)) = self.locs.iter().find(|(k, _)| *k == key) {
            return s;
        }
        let fs = self.file_sym(f);
        let len = self.tcx.files.get(f.0 as usize).map_or(0, |f| f.name.len() as u32);
        let s = self.obj.declare(b"", Bind::Local);
        let mut rec = [0u8; 16];
        rec[4..8].copy_from_slice(&len.to_le_bytes());
        rec[8..12].copy_from_slice(&line.to_le_bytes());
        rec[12..16].copy_from_slice(&col.to_le_bytes());
        let off = self.obj.define_data(s, Sec::Rodata, &rec, 4);
        self.obj.reloc(Sec::Rodata, off, fs);
        self.locs.push((key, s));
        s
    }

    /// 1-based line and column of byte `at` in file `f`: the column in
    /// chars when the source is at hand, else in bytes.
    fn line_col(&self, f: FileId, at: u32) -> (u32, u32) {
        let Some(sf) = self.tcx.files.get(f.0 as usize) else {
            return (1, 1);
        };
        if let Some(src) = self.srcs.get(f.0 as usize) {
            if !src.is_empty() {
                return sf.line_col(src, at);
            }
        }
        let line = match sf.line_starts.binary_search(&at) {
            Ok(i) => i,
            Err(i) => i.max(1) - 1,
        };
        (line as u32 + 1, at - sf.line_starts.get(line).copied().unwrap_or(0) + 1)
    }

    /// Words of each argument and where they go.
    fn abi(&mut self, params: &[TyId], ret: TyId, ext: bool) -> Abi {
        let rl = self.l(ret);
        let ret = if rl.zst() || rl.class == Class::Unsized {
            Ret::None
        } else if rl.size <= 4 {
            Ret::Regs(1)
        } else if rl.size <= 8 && (!ext || matches!(rl.class, Class::Int { .. })) {
            Ret::Regs(2)
        } else {
            Ret::Indirect
        };
        let mut ncrn: u32 = (ret == Ret::Indirect) as u32;
        let mut nsaa: u32 = 0;
        let mut args = Vec::new();
        for &p in params {
            let l = self.l(p);
            let n = l.words();
            let mut locs = Vec::new();
            if n == 0 {
                args.push(locs);
                continue;
            }
            if l.align >= 8 {
                ncrn = (ncrn + 1) & !1;
            }
            if ncrn + n <= 4 {
                for k in 0..n {
                    locs.push(WLoc::Reg((ncrn + k) as u8));
                }
                ncrn += n;
            } else if ncrn < 4 && nsaa == 0 {
                // a composite split between the last registers and the stack
                let mut k = 0;
                while ncrn < 4 {
                    locs.push(WLoc::Reg(ncrn as u8));
                    ncrn += 1;
                    k += 1;
                }
                while k < n {
                    locs.push(WLoc::Stack(nsaa));
                    nsaa += 4;
                    k += 1;
                }
            } else {
                ncrn = 4;
                if l.align >= 8 {
                    nsaa = (nsaa + 7) & !7;
                }
                for _ in 0..n {
                    locs.push(WLoc::Stack(nsaa));
                    nsaa += 4;
                }
            }
            args.push(locs);
        }
        Abi { args, ret, stack: nsaa }
    }

    /// The (params, ret, extern) of a callee.
    fn sig(&mut self, body: &Body, c: &Callee) -> R<(Vec<TyId>, TyId, bool, bool)> {
        match c {
            Callee::Fn(f) => {
                let d = self.tcx.func(*f);
                Ok((d.params.clone(), d.ret, d.kind == FnKind::Extern, d.diverges))
            }
            Callee::Ptr(op) => {
                let t = op_ty(self, body, op)?;
                match self.tcx.kind(t) {
                    TyKind::FnPtr(ps, r) => Ok((ps.clone(), *r, false, false)),
                    _ => Err(err("call through a value that is not a fn pointer")),
                }
            }
        }
    }

    /// The type of field `n` of `t` (of variant `v` for an enum).
    fn field_ty(&mut self, t: TyId, v: Option<u32>, n: u32) -> R<TyId> {
        match self.tcx.kind(t).clone() {
            TyKind::Tuple(ts) => ts.get(n as usize).copied().ok_or_else(|| err("tuple field out of range")),
            TyKind::Adt(a, args) => {
                let v = v.unwrap_or(0);
                let def = self.tcx.adt(a);
                let ok = def.variants.get(v as usize).map_or(false, |vd| (n as usize) < vd.fields.len());
                if !ok {
                    return Err(err("field out of range"));
                }
                Ok(self.tcx.field_ty(a, &args, v, n))
            }
            _ => Err(err("field of a type without fields")),
        }
    }

    fn field_off(&mut self, t: TyId, v: Option<u32>, n: u32) -> R<u32> {
        let l = self.lay.of(self.tcx, t);
        let offs = if l.tag.is_some() {
            l.variants.get(v.unwrap_or(0) as usize)
        } else {
            Some(&l.fields)
        };
        offs.and_then(|o| o.get(n as usize)).copied().ok_or_else(|| err("field offset out of range"))
    }
}

fn op_ty(cx: &mut Cx, body: &Body, op: &Operand) -> R<TyId> {
    match op {
        Operand::Const(c) => Ok(c.ty),
        Operand::Copy(p) | Operand::Move(p) => place_ty(cx, body, p),
    }
}

fn pointee(cx: &Cx, t: TyId) -> R<TyId> {
    match cx.tcx.kind(t) {
        TyKind::Ref(_, p) | TyKind::RawPtr(_, p) => Ok(*p),
        _ => Err(err("deref of a type that is not a pointer")),
    }
}

fn elem_ty(cx: &mut Cx, t: TyId) -> R<TyId> {
    match cx.tcx.kind(t) {
        TyKind::Array(e, _) | TyKind::Slice(e) => Ok(*e),
        TyKind::Str => Ok(cx.tcx.intern(TyKind::Int(IntTy::U8))),
        _ => Err(err("index of a type that is not an array or slice")),
    }
}

fn place_ty(cx: &mut Cx, body: &Body, p: &Place) -> R<TyId> {
    let mut t = body.locals.get(p.local.0 as usize).ok_or_else(|| err("local out of range"))?.ty;
    let mut v = None;
    for pr in &p.proj {
        match *pr {
            Proj::Deref => t = pointee(cx, t)?,
            Proj::Field(n) => {
                t = cx.field_ty(t, v, n)?;
                v = None;
                continue;
            }
            Proj::Index(_) | Proj::ConstIndex { .. } => t = elem_ty(cx, t)?,
            Proj::Subslice { from, to, from_end } => {
                // an array's is [T; to - from]; a slice's stays [T]
                if !from_end {
                    let e = elem_ty(cx, t)?;
                    t = cx.tcx.intern(TyKind::Array(e, to.wrapping_sub(from)));
                }
            }
            Proj::Downcast(d) => {
                v = Some(d);
                continue;
            }
        }
        v = None;
    }
    Ok(t)
}

/// How an overflow is reported: a branch to a cold block, or the flag
/// materialized in r3.
#[derive(Clone, Copy)]
enum Ovf {
    Branch(Label),
    Flag,
}

enum ColdKind {
    /// r0 = index, r1 = len already
    Bounds,
    /// load index and len first
    BoundsOps(Operand, Operand),
    Overflow(u32),
}

struct Cold {
    label: Label,
    kind: ColdKind,
    loc: Sym,
}

/// One function being lowered.
struct Fx<'c, 't> {
    cx: &'c mut Cx<'t>,
    body: &'c Body,
    a: Asm,
    blocks: Vec<Label>,
    ret_label: Label,
    slots: Vec<i32>,
    /// the register of each local kept in one (regalloc); for an 8-byte
    /// local, its low word's
    regs: Vec<Option<Reg>>,
    /// the high word's register of an 8-byte local in a register pair
    his: Vec<Option<Reg>>,
    /// block i's last statement is a CheckedBinOp whose result goes
    /// straight to its final place (the `(T, bool)` temporary elided)
    fwd: Vec<bool>,
    /// how many times each local appears in the body
    uses: Vec<u32>,
    /// pseudo-locals standing for a constant address used more than
    /// once: loaded in the prologue when they get a register, else
    /// rematerialized at each use
    konst: Vec<Option<Const>>,
    /// locals no code reads or writes (the flags of fused compares and
    /// checks): no slot, no register
    elided: Vec<bool>,
    /// sp offset of the area where unaligned aggregate arguments are
    /// copied before they are loaded as words
    argtmp: i32,
    ret_indirect: bool,
    ret: Ret,
    frame: Frame,
    cold: Vec<Cold>,
}

/// A constant's value in words.
enum CVal {
    None,
    Words(u32, u32),
    /// an address (and a length, for a fat pointer)
    Addr(Sym, Option<u32>),
}

/// The same value, whether copied or moved.
fn same(a: &Operand, b: &Operand) -> bool {
    match (a, b) {
        (Operand::Copy(p) | Operand::Move(p), Operand::Copy(q) | Operand::Move(q)) => p == q,
        _ => a == b,
    }
}

fn is_pow2(v: u32) -> bool {
    v != 0 && v & (v - 1) == 0
}

fn ovf_kind(op: BinOp) -> u32 {
    match op {
        BinOp::Add => OV_ADD,
        BinOp::Sub => OV_SUB,
        BinOp::Mul => OV_MUL,
        BinOp::Shl => OV_SHL,
        BinOp::Shr => OV_SHR,
        BinOp::Div => OV_DIV,
        _ => OV_REM,
    }
}

fn reg(n: u8) -> Reg {
    Reg(n)
}

fn is_cmp(op: BinOp) -> bool {
    matches!(op, BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge)
}

/// A local operand, read whole.
fn plain_local(op: &Operand) -> Option<Local> {
    match op {
        Operand::Copy(p) | Operand::Move(p) if p.proj.is_empty() => Some(p.local),
        _ => None,
    }
}

/// The operand's second register, or a junk one when it has none.
fn hi_or(locs: &[WLoc], w: usize) -> Reg {
    match locs.get(w) {
        Some(WLoc::Reg(r)) => reg(*r),
        _ => R12,
    }
}

impl<'c, 't> Fx<'c, 't> {
    // ------------------------------------------------------------------
    // memory helpers

    fn ldst(&mut self, load: bool, m: Mem, rt: Reg, base: Reg, off: i32) {
        let ok = if load { self.a.ldr(m, rt, Addr::Off(base, off)) } else { self.a.str(m, rt, Addr::Off(base, off)) };
        if !ok {
            debug_assert!(base != LR && (load || rt != LR));
            self.a.mov32(Flags::Keep, LR, off as u32);
            if load {
                self.a.ldr(m, rt, Addr::Idx(base, LR, 0));
            } else {
                self.a.str(m, rt, Addr::Idx(base, LR, 0));
            }
        }
    }

    fn ld(&mut self, m: Mem, rt: Reg, base: Reg, off: i32) {
        self.ldst(true, m, rt, base, off)
    }

    fn st(&mut self, m: Mem, rt: Reg, base: Reg, off: i32) {
        self.ldst(false, m, rt, base, off)
    }

    /// rd = rn + v (lr is the scratch for a constant that doesn't fit).
    fn add_imm(&mut self, rd: Reg, rn: Reg, v: i32) {
        if v == 0 {
            if rd != rn {
                self.a.mov(ANY, rd, Op2::r(rn));
            }
            return;
        }
        if !self.a.dp(Dp::Add, ANY, rd, rn, Op2::Imm(v as u32)) {
            debug_assert!(rn != LR);
            self.a.mov32(ANY, LR, v as u32);
            self.a.dp(Dp::Add, ANY, rd, rn, Op2::r(LR));
        }
    }

    fn mov(&mut self, rd: Reg, rs: Reg) {
        if rd != rs {
            self.a.mov(ANY, rd, Op2::r(rs));
        }
    }

    fn scalar_mem(size: u32, signed: bool) -> Mem {
        match (size, signed) {
            (1, false) => Mem::B,
            (1, true) => Mem::Sb,
            (2, false) => Mem::H,
            (2, true) => Mem::Sh,
            _ => Mem::W,
        }
    }

    /// Load a register-class value at base+off into lo (and hi).
    fn load_scalar(&mut self, l: L, base: Reg, off: i32, lo: Reg, hi: Reg) {
        match l.class {
            Class::Int { size, signed } if size <= 4 => {
                self.ld(Self::scalar_mem(size as u32, signed), lo, base, off);
            }
            _ => {
                // 8 bytes: lo last when lo is the base
                if lo == base {
                    self.ld(Mem::W, hi, base, off + 4);
                    self.ld(Mem::W, lo, base, off);
                } else {
                    self.ld(Mem::W, lo, base, off);
                    self.ld(Mem::W, hi, base, off + 4);
                }
            }
        }
    }

    fn store_scalar(&mut self, l: L, base: Reg, off: i32, lo: Reg, hi: Reg) {
        match l.class {
            Class::Int { size, .. } if size <= 4 => self.st(Self::scalar_mem(size as u32, false), lo, base, off),
            _ => {
                self.st(Mem::W, lo, base, off);
                self.st(Mem::W, hi, base, off + 4);
            }
        }
    }

    /// Load word `w` of a `size`-byte object with alignment `align` at
    /// base+off into `rd`, bytes past the end zero (lr is scratch, and
    /// r12 when the base is rd).
    fn load_word(&mut self, mut base: Reg, off: i32, size: u32, align: u32, w: u32, rd: Reg) {
        let o = off + 4 * w as i32;
        let n = (size - 4 * w).min(4);
        if align >= 4 {
            self.ld(Mem::W, rd, base, o);
            return;
        }
        if base == rd {
            self.mov(R12, rd);
            base = R12;
        }
        let step = if align >= 2 && n % 2 == 0 { 2 } else { 1 };
        let m = if step == 2 { Mem::H } else { Mem::B };
        self.ld(m, rd, base, o);
        let mut k = step;
        while k < n {
            self.ld(m, LR, base, o + k as i32);
            self.a.dp(Dp::Orr, ANY, rd, rd, Op2::Reg(LR, Shift { kind: ShiftKind::Lsl, amt: (8 * k) as u8 }));
            k += step;
        }
    }

    /// Store word `w` of `rs` into a `size`-byte object (inverse of
    /// load_word; r12 is scratch).
    fn store_word(&mut self, base: Reg, off: i32, size: u32, align: u32, w: u32, rs: Reg) {
        let o = off + 4 * w as i32;
        let n = (size - 4 * w).min(4);
        if align >= 4 && n == 4 {
            self.st(Mem::W, rs, base, o);
            return;
        }
        let step = if align >= 2 && n % 2 == 0 { 2 } else { 1 };
        let m = if step == 2 { Mem::H } else { Mem::B };
        self.st(m, rs, base, o);
        let mut k = step;
        while k < n {
            self.a.shift(ShiftKind::Lsr, ANY, R12, rs, (8 * k) as u8);
            self.st(m, R12, base, o + k as i32);
            k += step;
        }
    }

    /// Copy `size` bytes from s to d (non-overlapping or identical); r0
    /// is the scratch (and r0-r3, r12, lr for memcpy). d.0 is not r0 or
    /// r1, s.0 not r0.
    fn copy_mem(&mut self, d: (Reg, i32), s: (Reg, i32), size: u32, align: u32) {
        if size == 0 {
            return;
        }
        if size > INLINE_COPY {
            self.add_imm(R1, s.0, s.1);
            self.add_imm(R0, d.0, d.1);
            self.a.mov32(ANY, R2, size);
            let f = self.cx.ext("memcpy");
            self.a.bl(f);
            return;
        }
        let (step, m) = if align >= 4 {
            (4, Mem::W)
        } else if align >= 2 {
            (2, Mem::H)
        } else {
            (1, Mem::B)
        };
        let mut k = 0;
        while k < size {
            self.ld(m, R0, s.0, s.1 + k as i32);
            self.st(m, R0, d.0, d.1 + k as i32);
            k += step;
        }
    }

    // ------------------------------------------------------------------
    // places and operands

    fn l(&mut self, t: TyId) -> L {
        self.cx.l(t)
    }

    fn place_ty(&mut self, p: &Place) -> R<TyId> {
        place_ty(self.cx, self.body, p)
    }

    fn op_ty(&mut self, op: &Operand) -> R<TyId> {
        op_ty(self.cx, self.body, op)
    }

    fn reg_local(&self, l: Local) -> Option<Reg> {
        self.regs.get(l.0 as usize).copied().flatten()
    }

    /// The register of a whole single-register local.
    fn reg_place(&self, p: &Place) -> Option<Reg> {
        if p.proj.is_empty() && self.his.get(p.local.0 as usize).copied().flatten().is_none() {
            self.reg_local(p.local)
        } else {
            None
        }
    }

    /// The registers of a whole 8-byte local kept in a pair.
    fn pair_place(&self, p: &Place) -> Option<(Reg, Reg)> {
        if !p.proj.is_empty() {
            return None;
        }
        let i = p.local.0 as usize;
        match (self.regs.get(i).copied().flatten(), self.his.get(i).copied().flatten()) {
            (Some(lo), Some(hi)) => Some((lo, hi)),
            _ => None,
        }
    }

    fn reg_of(&self, op: &Operand) -> Option<Reg> {
        match op {
            Operand::Copy(p) | Operand::Move(p) => self.reg_place(p),
            Operand::Const(_) => None,
        }
    }

    fn local_base(&mut self, l: Local, rd: Reg) -> R<(Reg, i32)> {
        let i = l.0 as usize;
        if self.reg_local(l).is_some() {
            return Err(err("the address of a local kept in a register"));
        }
        let off = *self.slots.get(i).ok_or_else(|| err("local out of range"))?;
        if i == 0 && self.ret_indirect {
            self.ld(Mem::W, rd, SP, off);
            return Ok((rd, 0));
        }
        Ok((SP, off))
    }

    /// The address of a place: (base, offset, type). rd (one of r0-r3)
    /// is the scratch, with r12 and lr; the base may be sp or a
    /// register local.
    fn addr_of(&mut self, p: &Place, rd: Reg) -> R<(Reg, i32, TyId)> {
        let mut t = self.body.locals.get(p.local.0 as usize).ok_or_else(|| err("local out of range"))?.ty;
        // the length of the slice behind the last deref, when a
        // ConstIndex from the end needs it
        let mut fat: Option<Reg> = None;
        let (mut base, mut off, first) = match (self.reg_local(p.local), p.proj.first()) {
            (Some(r), Some(Proj::Deref)) => {
                t = pointee(self.cx, t)?;
                fat = self.his.get(p.local.0 as usize).copied().flatten();
                (r, 0, 1)
            }
            _ => {
                let (b, o) = self.local_base(p.local, rd)?;
                (b, o, 0)
            }
        };
        let mut v = None;
        for (k, pr) in p.proj.iter().enumerate().skip(first) {
            match *pr {
                Proj::Deref => {
                    if let Some(Proj::ConstIndex { from_end: true, .. }) = p.proj.get(k + 1) {
                        self.ld(Mem::W, R12, base, off + 4);
                        fat = Some(R12);
                    }
                    self.ld(Mem::W, rd, base, off);
                    base = rd;
                    off = 0;
                    t = pointee(self.cx, t)?;
                }
                Proj::Field(n) => {
                    off += self.cx.field_off(t, v, n)? as i32;
                    t = self.cx.field_ty(t, v, n)?;
                    v = None;
                    continue;
                }
                Proj::Downcast(d) => {
                    v = Some(d);
                    continue;
                }
                Proj::ConstIndex { offset, from_end, .. } => {
                    // the match has checked the length: no bounds check
                    let e = elem_ty(self.cx, t)?;
                    let es = self.l(e).size;
                    let n = match self.cx.tcx.kind(t) {
                        TyKind::Array(_, n) => Some(*n),
                        _ => None,
                    };
                    match (from_end, n) {
                        (false, _) => off += (offset * es) as i32,
                        (true, Some(n)) => off += (n.wrapping_sub(offset) * es) as i32,
                        (true, None) => {
                            let len = fat.take().ok_or_else(|| err("ConstIndex from the end of a slice without its length"))?;
                            // rd = base + off + (len - offset) * es
                            self.add_imm(rd, base, off);
                            self.add_imm(R12, len, -(offset as i32));
                            if es == 0 {
                            } else if is_pow2(es) {
                                let k = es.trailing_zeros() as u8;
                                self.a.dp(Dp::Add, ANY, rd, rd, Op2::Reg(R12, Shift { kind: ShiftKind::Lsl, amt: k }));
                            } else {
                                self.a.mov32(ANY, LR, es);
                                self.a.mla(rd, R12, LR, rd);
                            }
                            base = rd;
                            off = 0;
                        }
                    }
                    t = e;
                }
                Proj::Subslice { from, to, from_end } => {
                    // the match has checked the length: no bounds check;
                    // a slice's new length is ref_of's and len's business
                    let e = elem_ty(self.cx, t)?;
                    let es = self.l(e).size;
                    off += (from * es) as i32;
                    fat = None;
                    if !from_end {
                        t = self.cx.tcx.intern(TyKind::Array(e, to.wrapping_sub(from)));
                    }
                }
                Proj::Index(ix) => {
                    let e = elem_ty(self.cx, t)?;
                    let es = self.l(e).size;
                    let ir = match self.reg_local(ix) {
                        Some(r) => r,
                        None => {
                            let (ib, io) = self.local_base(ix, R12)?;
                            self.ld(Mem::W, R12, ib, io);
                            R12
                        }
                    };
                    self.add_imm(rd, base, off);
                    if es == 0 {
                    } else if is_pow2(es) {
                        let k = es.trailing_zeros() as u8;
                        self.a.dp(Dp::Add, ANY, rd, rd, Op2::Reg(ir, Shift { kind: ShiftKind::Lsl, amt: k }));
                    } else {
                        self.a.mov32(ANY, LR, es);
                        self.a.mla(rd, ir, LR, rd);
                    }
                    base = rd;
                    off = 0;
                    t = e;
                }
            }
            v = None;
        }
        Ok((base, off, t))
    }

    fn const_val(&mut self, c: &Const) -> R<CVal> {
        let l = self.l(c.ty);
        Ok(match &c.kind {
            ConstKind::Zst => CVal::None,
            ConstKind::Int(v) | ConstKind::Float(v) => {
                if l.zst() {
                    return Ok(CVal::None);
                }
                let mut lo = *v as u32;
                if let Class::Int { size, signed: true } = l.class {
                    if size < 4 {
                        let sh = 32 - 8 * size as u32;
                        lo = (((lo << sh) as i32) >> sh) as u32;
                    }
                }
                CVal::Words(lo, (*v >> 32) as u32)
            }
            ConstKind::Str(d) => {
                let len = match self.cx.tcx.data.get(d.0 as usize) {
                    Some(DataDef::Bytes(b)) => b.len() as u32,
                    _ => return Err(err("a Str constant whose data is not bytes")),
                };
                CVal::Addr(self.data_sym(d.0)?, Some(len))
            }
            ConstKind::DataAddr(d) => CVal::Addr(self.data_sym(d.0)?, None),
            ConstKind::FnAddr(f) => CVal::Addr(self.fn_sym(*f)?, None),
        })
    }

    fn data_sym(&self, d: u32) -> R<Sym> {
        self.cx.data.get(d as usize).copied().ok_or_else(|| err("data id out of range"))
    }

    fn fn_sym(&self, f: FnId) -> R<Sym> {
        self.cx.fns.get(f.0 as usize).copied().ok_or_else(|| err("fn id out of range"))
    }

    /// An integer constant operand that fits 32 bits, normalized.
    fn imm_of(&mut self, op: &Operand) -> R<Option<u32>> {
        if let Operand::Const(c) = op {
            if matches!(c.kind, ConstKind::Int(_)) && self.l(c.ty).size <= 4 {
                if let CVal::Words(lo, _) = self.const_val(c)? {
                    return Ok(Some(lo));
                }
            }
        }
        Ok(None)
    }

    /// Load a register-class operand (or a small aggregate's words) into
    /// lo (and hi). The address scratch is lo when it is one of r0-r3,
    /// else r0.
    fn load_op(&mut self, op: &Operand, lo: Reg, hi: Reg) -> R<()> {
        match op {
            Operand::Const(c) => match self.const_val(c)? {
                CVal::None => {}
                CVal::Words(a, b) => {
                    self.a.mov32(ANY, lo, a);
                    if self.l(c.ty).size > 4 {
                        self.a.mov32(ANY, hi, b);
                    }
                }
                CVal::Addr(s, len) => {
                    self.a.mov_addr(lo, s, 0);
                    if let Some(n) = len {
                        self.a.mov32(ANY, hi, n);
                    }
                }
            },
            Operand::Copy(p) | Operand::Move(p) => {
                if let Some(r) = self.reg_place(p) {
                    self.mov(lo, r);
                    return Ok(());
                }
                if let Some((rl, rh)) = self.pair_place(p) {
                    self.mov(lo, rl);
                    self.mov(hi, rh);
                    return Ok(());
                }
                if p.proj.is_empty() {
                    if let Some(Some(c)) = self.konst.get(p.local.0 as usize) {
                        let c = Operand::Const(c.clone());
                        return self.load_op(&c, lo, hi);
                    }
                }
                let ar = if lo.0 <= 3 { lo } else { R0 };
                let (b, o, t) = self.addr_of(p, ar)?;
                let l = self.l(t);
                if l.zst() {
                    return Ok(());
                }
                if !l.in_regs() {
                    if l.size <= 8 {
                        // a small aggregate as words, lo last (it may be the base)
                        if l.size > 4 {
                            self.load_word(b, o, l.size, l.align, 1, hi);
                        }
                        self.load_word(b, o, l.size, l.align, 0, lo);
                        return Ok(());
                    }
                    return Err(err("an aggregate operand where a scalar was expected"));
                }
                self.load_scalar(l, b, o, lo, hi);
            }
        }
        Ok(())
    }

    /// The register holding a 32-bit operand: its own, or `tmp` loaded.
    fn src(&mut self, op: &Operand, tmp: Reg) -> R<Reg> {
        if let Some(r) = self.reg_of(op) {
            return Ok(r);
        }
        self.load_op(op, tmp, R12)?;
        Ok(tmp)
    }

    /// Normalize a narrow integer in r to its type (registers hold
    /// sign- or zero-extended values).
    fn norm(&mut self, r: Reg, t: TyId) {
        if matches!(self.cx.tcx.kind(t), TyKind::Bool) {
            return;
        }
        let l = self.l(t);
        if let Class::Int { size, signed } = l.class {
            let e = match (size, signed) {
                (1, true) => Ext::Sxtb,
                (1, false) => Ext::Uxtb,
                (2, true) => Ext::Sxth,
                (2, false) => Ext::Uxth,
                _ => return,
            };
            self.a.ext(e, r, r, 0);
        }
    }

    /// Store lo (and hi) into a place of a register-class type, or the
    /// words of a small aggregate. r2 is the address scratch, so lo and
    /// hi are not r2.
    fn store_place(&mut self, p: &Place, lo: Reg, hi: Reg) -> R<()> {
        if let Some((rl, rh)) = self.pair_place(p) {
            self.mov(rl, lo);
            self.mov(rh, hi);
            return Ok(());
        }
        if let Some(r) = self.reg_place(p) {
            self.mov(r, lo);
            let t = self.body.locals[p.local.0 as usize].ty;
            self.norm(r, t);
            return Ok(());
        }
        let (b, o, t) = self.addr_of(p, R2)?;
        let l = self.l(t);
        if l.zst() {
            return Ok(());
        }
        if l.in_regs() {
            self.store_scalar(l, b, o, lo, hi);
        } else if l.size <= 8 {
            self.store_word(b, o, l.size, l.align, 0, lo);
            if l.size > 4 {
                self.store_word(b, o, l.size, l.align, 1, hi);
            }
        } else {
            return Err(err("storing registers into a large aggregate"));
        }
        Ok(())
    }

    /// The register a result for p should be computed in: p's own, or r0.
    fn dst(&self, p: &Place) -> Reg {
        self.reg_place(p).unwrap_or(R0)
    }

    /// Finish a 32-bit result computed in `r` (from `dst(p)`).
    fn put(&mut self, p: &Place, r: Reg, norm: bool) -> R<()> {
        if let Some(pr) = self.reg_place(p) {
            debug_assert!(pr == r);
            if norm {
                let t = self.body.locals[p.local.0 as usize].ty;
                self.norm(pr, t);
            }
            return Ok(());
        }
        self.store_place(p, r, R1)
    }

    /// Write operand `op` (with layout `l`) to memory at d. d.0 is not
    /// r0, r1 or r3.
    fn op_to(&mut self, op: &Operand, l: L, d: (Reg, i32)) -> R<()> {
        if l.zst() {
            return Ok(());
        }
        if l.in_regs() || matches!(op, Operand::Const(_)) {
            let lo = match self.reg_of(op) {
                Some(r) => r,
                None => {
                    self.load_op(op, R0, R1)?;
                    R0
                }
            };
            if l.in_regs() {
                self.store_scalar(l, d.0, d.1, lo, R1);
            } else {
                self.store_word(d.0, d.1, l.size, l.align, 0, lo);
                if l.size > 4 {
                    self.store_word(d.0, d.1, l.size, l.align, 1, R1);
                }
            }
            return Ok(());
        }
        let (Operand::Copy(p) | Operand::Move(p)) = op else { unreachable!() };
        let (sb, so, _) = self.addr_of(p, R3)?;
        self.copy_mem(d, (sb, so), l.size, l.align);
        Ok(())
    }

    // ------------------------------------------------------------------
    // statements

    fn stmt(&mut self, s: &Stmt) -> R<()> {
        match &s.kind {
            StmtKind::Assign(p, rv) => self.assign(p, rv),
            StmtKind::SetDiscriminant(p, v) => {
                let (b, o, t) = self.addr_of(p, R2)?;
                self.set_discr(t, *v, b, o)
            }
            StmtKind::StorageLive(_) | StmtKind::StorageDead(_) | StmtKind::FakeRead(_) | StmtKind::Nop => Ok(()),
        }
    }

    /// Write variant v's tag at b+o (b is not r0).
    fn set_discr(&mut self, t: TyId, v: u32, b: Reg, o: i32) -> R<()> {
        let l = self.l(t);
        if let Some((ts, _)) = l.tag {
            let d = match self.cx.tcx.kind(t) {
                TyKind::Adt(a, _) => {
                    self.cx.tcx.adt(*a).variants.get(v as usize).ok_or_else(|| err("variant out of range"))?.discr
                }
                _ => return Err(err("SetDiscriminant on a type that is not an enum")),
            };
            self.a.mov32(ANY, R0, d as u32);
            self.st(Self::scalar_mem(ts as u32, false), R0, b, o);
        }
        Ok(())
    }

    fn assign(&mut self, p: &Place, rv: &Rvalue) -> R<()> {
        let dt = self.place_ty(p)?;
        let dl = self.l(dt);
        if dl.zst() {
            return Ok(());
        }
        match rv {
            Rvalue::Use(op) => {
                if dl.in_regs() {
                    if let Some(r) = self.reg_place(p) {
                        // same type: already normalized
                        return self.load_op(op, r, R1);
                    }
                    let lo = match self.reg_of(op) {
                        Some(r) => r,
                        None => {
                            self.load_op(op, R0, R1)?;
                            R0
                        }
                    };
                    return self.store_place(p, lo, R1);
                }
                let (b, o, _) = self.addr_of(p, R2)?;
                self.op_to(op, dl, (b, o))
            }
            Rvalue::Ref(_, q) => {
                self.ref_of(q)?;
                self.store_place(p, R0, R1)
            }
            Rvalue::Repeat(op, n) => self.repeat(p, dl, op, *n),
            Rvalue::BinOp(op, a, b) => self.binop(p, *op, a, b),
            Rvalue::CheckedBinOp(op, a, b) => {
                self.checked(*op, a, b, Ovf::Flag, R0)?;
                self.store_checked(p, dt, true)
            }
            Rvalue::UnOp(op, a) => self.unop(p, *op, a),
            Rvalue::Cast(k, a, to) => self.cast(p, *k, a, *to),
            Rvalue::Aggregate(k, ops) => self.aggregate(p, dt, k, ops),
            Rvalue::Discriminant(q) => {
                let rd = self.dst(p);
                self.discriminant(q, rd)?;
                if dl.size > 4 {
                    self.a.shift(ShiftKind::Asr, ANY, R1, R0, 32);
                }
                if self.reg_place(p).is_some() {
                    self.norm(rd, dt);
                    return Ok(());
                }
                self.store_place(p, R0, R1)
            }
            Rvalue::Len(q) => {
                let rd = self.dst(p);
                self.len(q, rd)?;
                self.put(p, rd, false)
            }
            Rvalue::Subslice(_, q, start, end) => {
                self.subslice(q, start, end)?;
                self.store_place(p, R0, R1)
            }
        }
    }

    /// r0 (and r1) = &q.
    fn ref_of(&mut self, q: &Place) -> R<()> {
        let qt = self.place_ty(q)?;
        if self.l(qt).class == Class::Unsized {
            // &*fat or a subslice of one: a fat pointer
            return self.slice_parts(q);
        }
        let (b, o, _) = self.addr_of(q, R0)?;
        self.add_imm(R0, b, o);
        Ok(())
    }

    /// r0, r1 = the pointer and length of an unsized place: `*fat`, or a
    /// slice `Subslice` of one.
    fn slice_parts(&mut self, q: &Place) -> R<()> {
        match q.proj.split_last() {
            Some((Proj::Deref, pre)) => {
                let pre = Place { local: q.local, proj: pre.to_vec() };
                self.load_op(&Operand::Copy(pre), R0, R1)
            }
            Some((&Proj::Subslice { from, to, from_end: true }, pre)) => {
                let pre = Place { local: q.local, proj: pre.to_vec() };
                self.slice_parts(&pre)?;
                let pt = self.place_ty(&pre)?;
                let e = elem_ty(self.cx, pt)?;
                let es = self.l(e).size;
                self.add_imm(R0, R0, (from * es) as i32);
                self.add_imm(R1, R1, -((from + to) as i32));
                Ok(())
            }
            _ => Err(err("an unsized place that is neither a deref nor a subslice of one")),
        }
    }

    fn len(&mut self, q: &Place, rd: Reg) -> R<()> {
        let qt = self.place_ty(q)?;
        if let TyKind::Array(_, n) = self.cx.tcx.kind(qt) {
            let n = *n;
            self.a.mov32(ANY, rd, n);
            return Ok(());
        }
        if let Some((Proj::Subslice { .. }, _)) = q.proj.split_last() {
            self.slice_parts(q)?;
            self.mov(rd, R1);
            return Ok(());
        }
        let Some((Proj::Deref, pre)) = q.proj.split_last() else {
            return Err(err("Len of a place that is neither an array nor a deref of a slice"));
        };
        let pre = Place { local: q.local, proj: pre.to_vec() };
        if let Some((_, rh)) = self.pair_place(&pre) {
            self.mov(rd, rh);
            return Ok(());
        }
        let (b, o, _) = self.addr_of(&pre, R0)?;
        self.ld(Mem::W, rd, b, o + 4);
        Ok(())
    }

    fn subslice(&mut self, q: &Place, start: &Operand, end: &Operand) -> R<()> {
        self.load_op(start, R2, R3)?;
        self.load_op(end, R3, R1)?;
        let qt = self.place_ty(q)?;
        let e = elem_ty(self.cx, qt)?;
        let es = self.l(e).size;
        let (b, o, _) = self.addr_of(q, R0)?;
        self.add_imm(R0, b, o);
        if is_pow2(es) {
            let k = es.trailing_zeros() as u8;
            self.a.dp(Dp::Add, ANY, R0, R0, Op2::Reg(R2, Shift { kind: ShiftKind::Lsl, amt: k }));
        } else if es != 0 {
            self.a.mov32(ANY, R12, es);
            self.a.mla(R0, R2, R12, R0);
        }
        self.a.dp(Dp::Sub, ANY, R1, R3, Op2::r(R2));
        Ok(())
    }

    fn repeat(&mut self, p: &Place, dl: L, op: &Operand, n: u32) -> R<()> {
        let Some((e, es)) = dl.elem else {
            return Err(err("Repeat into a place that is not an array"));
        };
        let el = self.l(e);
        if n == 0 || el.zst() {
            return Ok(());
        }
        if el.in_regs() {
            let (b, o, _) = self.addr_of(p, R2)?;
            if n <= 4 {
                for i in 0..n {
                    self.op_to(op, el, (b, o + (i * es) as i32))?;
                }
                return Ok(());
            }
            self.load_op(op, R0, R1)?;
            self.add_imm(R2, b, o);
            self.add_imm(R3, R2, (n * es) as i32);
            let top = self.a.label();
            self.a.bind(top);
            self.store_scalar(el, R2, 0, R0, R1);
            self.add_imm(R2, R2, es as i32);
            self.a.cmp(R2, Op2::r(R3));
            self.a.bcond(Cond::Lo, top);
            return Ok(());
        }
        // aggregates: the first element, then doubling copies
        let (b, o, _) = self.addr_of(p, R2)?;
        self.op_to(op, el, (b, o))?;
        let mut k = 1;
        while k < n {
            let cnt = k.min(n - k);
            let (b, o, _) = self.addr_of(p, R2)?;
            self.copy_mem((b, o + (k * es) as i32), (b, o), cnt * es, el.align);
            k *= 2;
        }
        Ok(())
    }

    fn aggregate(&mut self, p: &Place, dt: TyId, k: &AggKind, ops: &[Operand]) -> R<()> {
        let v = match k {
            AggKind::Adt(_, v, _) => Some(*v),
            _ => None,
        };
        let mut base = None;
        for (i, op) in ops.iter().enumerate() {
            let (fo, ft) = match k {
                AggKind::Array(e) => {
                    let es = self.l(*e).size;
                    (es * i as u32, *e)
                }
                _ => (self.cx.field_off(dt, v, i as u32)?, self.cx.field_ty(dt, v, i as u32)?),
            };
            let fl = self.l(ft);
            // a memcpy (a field over 64 bytes) loses r2
            let (b, o) = match base {
                Some(x) => x,
                None => {
                    let (b, o, _) = self.addr_of(p, R2)?;
                    (b, o)
                }
            };
            base = if b == R2 && fl.size > INLINE_COPY { None } else { Some((b, o)) };
            self.op_to(op, fl, (b, o + fo as i32))?;
        }
        if let Some(v) = v {
            let (b, o) = match base {
                Some(x) => x,
                None => {
                    let (b, o, _) = self.addr_of(p, R2)?;
                    (b, o)
                }
            };
            self.set_discr(dt, v, b, o)?;
        }
        Ok(())
    }

    /// rd = the discriminant of q (sign- or zero-extended from the tag).
    fn discriminant(&mut self, q: &Place, rd: Reg) -> R<()> {
        let (b, o, t) = self.addr_of(q, R0)?;
        let l = self.l(t);
        match l.tag {
            Some((ts, signed)) => self.ld(Self::scalar_mem(ts as u32, signed), rd, b, o),
            None => {
                let d = match self.cx.tcx.kind(t) {
                    TyKind::Adt(a, _) => self.cx.tcx.adt(*a).variants.first().map_or(0, |v| v.discr),
                    _ => return Err(err("Discriminant of a type that is not an enum")),
                };
                self.a.mov32(ANY, rd, d as u32);
            }
        }
        Ok(())
    }

    /// Store the result of a CheckedBinOp (r0, r1) and, when `flag`, the
    /// overflow flag in r3.
    fn store_checked(&mut self, p: &Place, dt: TyId, flag: bool) -> R<()> {
        let rt = self.cx.field_ty(dt, None, 0)?;
        let rl = self.l(rt);
        let fo = self.cx.field_off(dt, None, 1)? as i32;
        let r0o = self.cx.field_off(dt, None, 0)? as i32;
        let (b, o, _) = self.addr_of(p, R2)?;
        self.store_scalar(rl, b, o + r0o, R0, R1);
        if flag {
            self.st(Mem::B, R3, b, o + fo);
        }
        Ok(())
    }

    // ------------------------------------------------------------------
    // arithmetic

    fn call_ext(&mut self, name: &str) {
        let s = self.cx.ext(name);
        self.a.bl(s);
    }

    /// The 32-bit operands: a's register (or r0), and b as an immediate
    /// `imm` accepts or its register (or r2).
    fn src2(&mut self, a: &Operand, b: &Operand, imm: &dyn Fn(u32) -> bool) -> R<(Reg, Op2)> {
        let ra = self.src(a, R0)?;
        if let Some(v) = self.imm_of(b)? {
            if imm(v) {
                return Ok((ra, Op2::Imm(v)));
            }
        }
        let rb = self.src(b, R2)?;
        Ok((ra, Op2::r(rb)))
    }

    /// Flags for comparing a with b, and the condition that means "true";
    /// None for floats (then r0 holds the bool).
    fn compare(&mut self, op: BinOp, a: &Operand, b: &Operand) -> R<Option<Cond>> {
        let t = self.op_ty(a)?;
        let l = self.l(t);
        if let Some(f) = l.float {
            return self.fcompare(op, a, b, f).map(|_| None);
        }
        let s = l.signed();
        let c = |sg: Cond, un: Cond| if s { sg } else { un };
        if l.size <= 4 {
            let (ra, b2) = self.src2(a, b, &|v| enc::test_imm_ok(Test::Cmp, v))?;
            self.a.cmp(ra, b2);
            return Ok(Some(match op {
                BinOp::Eq => Cond::Eq,
                BinOp::Ne => Cond::Ne,
                BinOp::Lt => c(Cond::Lt, Cond::Lo),
                BinOp::Le => c(Cond::Le, Cond::Ls),
                BinOp::Gt => c(Cond::Gt, Cond::Hi),
                _ => c(Cond::Ge, Cond::Hs),
            }));
        }
        self.load_op(a, R0, R1)?;
        self.load_op(b, R2, R3)?;
        Ok(Some(match op {
            BinOp::Eq | BinOp::Ne => {
                self.a.cmp(R0, Op2::r(R2));
                self.a.it(Cond::Eq, &[]);
                self.a.cmp(R1, Op2::r(R3));
                if op == BinOp::Eq {
                    Cond::Eq
                } else {
                    Cond::Ne
                }
            }
            BinOp::Lt | BinOp::Ge => {
                self.a.cmp(R0, Op2::r(R2));
                self.a.dp(Dp::Sbc, Flags::Set, R12, R1, Op2::r(R3));
                if op == BinOp::Lt {
                    c(Cond::Lt, Cond::Lo)
                } else {
                    c(Cond::Ge, Cond::Hs)
                }
            }
            _ => {
                self.a.cmp(R2, Op2::r(R0));
                self.a.dp(Dp::Sbc, Flags::Set, R12, R3, Op2::r(R1));
                if op == BinOp::Gt {
                    c(Cond::Lt, Cond::Lo)
                } else {
                    c(Cond::Ge, Cond::Hs)
                }
            }
        }))
    }

    fn fcompare(&mut self, op: BinOp, a: &Operand, b: &Operand, f: FloatTy) -> R<()> {
        let d = f == FloatTy::F64;
        self.load_op(a, R0, R1)?;
        self.load_op(b, if d { R2 } else { R1 }, R3)?;
        let name = match (op, d) {
            (BinOp::Eq | BinOp::Ne, false) => "__aeabi_fcmpeq",
            (BinOp::Lt, false) => "__aeabi_fcmplt",
            (BinOp::Le, false) => "__aeabi_fcmple",
            (BinOp::Gt, false) => "__aeabi_fcmpgt",
            (BinOp::Ge, false) => "__aeabi_fcmpge",
            (BinOp::Eq | BinOp::Ne, true) => "__aeabi_dcmpeq",
            (BinOp::Lt, true) => "__aeabi_dcmplt",
            (BinOp::Le, true) => "__aeabi_dcmple",
            (BinOp::Gt, true) => "__aeabi_dcmpgt",
            (BinOp::Ge, true) => "__aeabi_dcmpge",
            _ => return Err(err("a float comparison that isn't one")),
        };
        self.call_ext(name);
        if op == BinOp::Ne {
            self.a.dp(Dp::Eor, ANY, R0, R0, Op2::Imm(1));
        }
        Ok(())
    }

    /// rd = cond ? 1 : 0, from live flags.
    fn set_cond(&mut self, c: Cond, rd: Reg) {
        self.a.it(c, &[false]);
        self.a.mov(ANY, rd, Op2::Imm(1));
        self.a.mov(ANY, rd, Op2::Imm(0));
    }

    /// p = a op b (wrapping).
    fn binop(&mut self, p: &Place, op: BinOp, a: &Operand, b: &Operand) -> R<()> {
        if is_cmp(op) {
            let rd = self.dst(p);
            match self.compare(op, a, b)? {
                Some(c) => self.set_cond(c, rd),
                None => self.mov(rd, R0),
            }
            return self.put(p, rd, false);
        }
        let t = self.op_ty(a)?;
        let l = self.l(t);
        if let Some(f) = l.float {
            self.fbinop(op, a, b, f)?;
            return self.store_place(p, R0, R1);
        }
        let s = l.signed();
        if l.size > 4 {
            self.binop64(op, a, b, s)?;
            return self.store_place(p, R0, R1);
        }
        let rd = self.dst(p);
        let bits = l.size * 8;
        let mut norm = false;
        match op {
            BinOp::Add | BinOp::Sub | BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor => {
                let dop = match op {
                    BinOp::Add => Dp::Add,
                    BinOp::Sub => Dp::Sub,
                    BinOp::BitAnd => Dp::And,
                    BinOp::BitOr => Dp::Orr,
                    _ => Dp::Eor,
                };
                let (ra, b2) = self.src2(a, b, &|v| enc::dp_imm_ok(dop, ANY, v))?;
                self.a.dp(dop, ANY, rd, ra, b2);
                norm = matches!(op, BinOp::Add | BinOp::Sub);
            }
            BinOp::Mul => {
                let ra = self.src(a, R0)?;
                let rb = self.src(b, R2)?;
                self.a.mul(ANY, rd, ra, rb);
                norm = true;
            }
            BinOp::Div | BinOp::Rem => {
                let ra = self.src(a, R0)?;
                let rb = self.src(b, R2)?;
                if op == BinOp::Div {
                    self.a.div(s, rd, ra, rb);
                } else {
                    self.a.div(s, R12, ra, rb);
                    self.a.mls(rd, R12, rb, ra);
                }
            }
            BinOp::Shl | BinOp::Shr => {
                let ra = self.src(a, R0)?;
                let k = match (op, s) {
                    (BinOp::Shl, _) => ShiftKind::Lsl,
                    (_, true) => ShiftKind::Asr,
                    _ => ShiftKind::Lsr,
                };
                match self.imm_of(b)? {
                    Some(v) if v & (bits - 1) != 0 => {
                        self.a.shift(k, ANY, rd, ra, (v & (bits - 1)) as u8);
                    }
                    Some(_) => self.mov(rd, ra),
                    None => {
                        self.load_op(b, R2, R3)?;
                        self.a.dp(Dp::And, ANY, R2, R2, Op2::Imm(bits - 1));
                        self.a.shift_reg(k, ANY, rd, ra, R2);
                    }
                }
                norm = op == BinOp::Shl;
            }
            _ => unreachable!(),
        }
        self.put(p, rd, norm)
    }

    /// r0:r1 = a op b on 64 bits.
    fn binop64(&mut self, op: BinOp, a: &Operand, b: &Operand, s: bool) -> R<()> {
        self.load_op(a, R0, R1)?;
        self.load_op(b, R2, R3)?;
        match op {
            BinOp::Add | BinOp::Sub => {
                let (lo, hi) = if op == BinOp::Add { (Dp::Add, Dp::Adc) } else { (Dp::Sub, Dp::Sbc) };
                self.a.dp(lo, Flags::Set, R0, R0, Op2::r(R2));
                self.a.dp(hi, ANY, R1, R1, Op2::r(R3));
            }
            BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor => {
                let d = match op {
                    BinOp::BitAnd => Dp::And,
                    BinOp::BitOr => Dp::Orr,
                    _ => Dp::Eor,
                };
                self.a.dp(d, ANY, R0, R0, Op2::r(R2));
                self.a.dp(d, ANY, R1, R1, Op2::r(R3));
            }
            BinOp::Mul => self.mul64(),
            BinOp::Div | BinOp::Rem => {
                self.call_ext(if s { "__aeabi_ldivmod" } else { "__aeabi_uldivmod" });
                if op == BinOp::Rem {
                    self.a.mov(ANY, R0, Op2::r(R2));
                    self.a.mov(ANY, R1, Op2::r(R3));
                }
            }
            BinOp::Shl | BinOp::Shr => {
                self.a.dp(Dp::And, ANY, R2, R2, Op2::Imm(63));
                self.call_ext(match (op, s) {
                    (BinOp::Shl, _) => "__aeabi_llsl",
                    (_, true) => "__aeabi_lasr",
                    _ => "__aeabi_llsr",
                });
            }
            _ => unreachable!(),
        }
        Ok(())
    }

    /// r0:r1 = r0:r1 * r2:r3 (low 64 bits).
    fn mul64(&mut self) {
        self.a.mull(Mull::Umull, R12, LR, R0, R2);
        self.a.mla(LR, R0, R3, LR);
        self.a.mla(R1, R1, R2, LR);
        self.a.mov(ANY, R0, Op2::r(R12));
    }

    fn fbinop(&mut self, op: BinOp, a: &Operand, b: &Operand, f: FloatTy) -> R<()> {
        let d = f == FloatTy::F64;
        self.load_op(a, R0, R1)?;
        self.load_op(b, if d { R2 } else { R1 }, R3)?;
        let name = match (op, d) {
            (BinOp::Add, false) => "__aeabi_fadd",
            (BinOp::Sub, false) => "__aeabi_fsub",
            (BinOp::Mul, false) => "__aeabi_fmul",
            (BinOp::Div, false) => "__aeabi_fdiv",
            (BinOp::Rem, false) => "fmodf",
            (BinOp::Add, true) => "__aeabi_dadd",
            (BinOp::Sub, true) => "__aeabi_dsub",
            (BinOp::Mul, true) => "__aeabi_dmul",
            (BinOp::Div, true) => "__aeabi_ddiv",
            (BinOp::Rem, true) => "fmod",
            _ => return Err(err("a float operation that floats don't have")),
        };
        self.call_ext(name);
        Ok(())
    }

    fn ovf_at(&mut self, c: Cond, ovf: Ovf) {
        match ovf {
            Ovf::Branch(l) => self.a.bcond(c, l),
            Ovf::Flag => self.set_cond(c, R3),
        }
    }

    /// a op b with the overflow reported through `ovf`: a 32-bit result
    /// in rd (r0 or a register local), a 64-bit one in r0:r1.
    fn checked(&mut self, op: BinOp, a: &Operand, b: &Operand, ovf: Ovf, rd: Reg) -> R<()> {
        let t = self.op_ty(a)?;
        let l = self.l(t);
        let s = l.signed();
        let size = l.size;
        match op {
            BinOp::Add | BinOp::Sub | BinOp::Mul if size <= 4 => {
                let wide = size == 4;
                if op == BinOp::Mul {
                    let ra = self.src(a, R0)?;
                    let rb = self.src(b, R2)?;
                    if wide {
                        if s {
                            self.a.mull(Mull::Smull, rd, R1, ra, rb);
                            self.a.cmp(R1, Op2::Reg(rd, Shift { kind: ShiftKind::Asr, amt: 31 }));
                        } else {
                            self.a.mull(Mull::Umull, rd, R1, ra, rb);
                            self.a.cmp(R1, Op2::Imm(0));
                        }
                        self.ovf_at(Cond::Ne, ovf);
                        return Ok(());
                    }
                    self.a.mul(ANY, rd, ra, rb);
                } else {
                    let dop = if op == BinOp::Add { Dp::Add } else { Dp::Sub };
                    let f = if wide { Flags::Set } else { ANY };
                    let (ra, b2) = self.src2(a, b, &|v| enc::dp_imm_ok(dop, f, v))?;
                    self.a.dp(dop, f, rd, ra, b2);
                    if wide {
                        let c = match (op, s) {
                            (_, true) => Cond::Vs,
                            (BinOp::Add, false) => Cond::Hs,
                            _ => Cond::Lo,
                        };
                        self.ovf_at(c, ovf);
                        return Ok(());
                    }
                }
                // 8 and 16 bits: computed in 32, then a range check
                if s {
                    self.a.ext(if size == 1 { Ext::Sxtb } else { Ext::Sxth }, R1, rd, 0);
                    self.a.cmp(R1, Op2::r(rd));
                } else {
                    self.a.shift(ShiftKind::Lsr, Flags::Set, R1, rd, (size * 8) as u8);
                }
                self.ovf_at(Cond::Ne, ovf);
            }
            BinOp::Add | BinOp::Sub => {
                self.load_op(a, R0, R1)?;
                self.load_op(b, R2, R3)?;
                let (lo, hi) = if op == BinOp::Add { (Dp::Add, Dp::Adc) } else { (Dp::Sub, Dp::Sbc) };
                self.a.dp(lo, Flags::Set, R0, R0, Op2::r(R2));
                self.a.dp(hi, Flags::Set, R1, R1, Op2::r(R3));
                let c = match (op, s) {
                    (_, true) => Cond::Vs,
                    (BinOp::Add, false) => Cond::Hs,
                    _ => Cond::Lo,
                };
                self.ovf_at(c, ovf);
            }
            BinOp::Mul => {
                self.load_op(a, R0, R1)?;
                self.load_op(b, R2, R3)?;
                self.call_ext(if s { "__rsc_mulo_i64" } else { "__rsc_mulo_u64" });
                // r0:r1 = the product, r2 = overflowed
                self.a.cmp(R2, Op2::Imm(0));
                self.ovf_at(Cond::Ne, ovf);
            }
            BinOp::Shl | BinOp::Shr => {
                let bt = self.op_ty(b)?;
                let b64 = self.l(bt).size > 4;
                let bits = size * 8;
                let k = match (op, s) {
                    (BinOp::Shl, _) => ShiftKind::Lsl,
                    (_, true) => ShiftKind::Asr,
                    _ => ShiftKind::Lsr,
                };
                if size <= 4 {
                    let ra = self.src(a, R0)?;
                    let rb = if b64 {
                        self.load_op(b, R2, R3)?;
                        R2
                    } else {
                        self.src(b, R2)?
                    };
                    if b64 {
                        self.a.cmp(R3, Op2::Imm(0));
                        self.a.it(Cond::Eq, &[]);
                    }
                    self.a.cmp(rb, Op2::Imm(bits));
                    // the shift keeps the flags: rd may be rb
                    self.a.shift_reg(k, Flags::Keep, rd, ra, rb);
                    self.ovf_at(Cond::Hs, ovf);
                } else {
                    self.load_op(a, R0, R1)?;
                    self.load_op(b, R2, R3)?;
                    self.a.dp(Dp::And, ANY, R2, R2, Op2::Imm(63));
                    self.call_ext(match k {
                        ShiftKind::Lsl => "__aeabi_llsl",
                        ShiftKind::Asr => "__aeabi_lasr",
                        _ => "__aeabi_llsr",
                    });
                    // the amount again: the call took r2, r3
                    self.load_op(b, R2, R3)?;
                    if b64 {
                        self.a.cmp(R3, Op2::Imm(0));
                        self.a.it(Cond::Eq, &[]);
                    }
                    self.a.cmp(R2, Op2::Imm(bits));
                    self.ovf_at(Cond::Hs, ovf);
                }
            }
            _ => return Err(err("CheckedBinOp of an operation that isn't checked")),
        }
        Ok(())
    }

    fn unop(&mut self, p: &Place, op: UnOp, a: &Operand) -> R<()> {
        let t = self.op_ty(a)?;
        let l = self.l(t);
        if l.size > 4 {
            self.load_op(a, R0, R1)?;
            match op {
                UnOp::Not => {
                    self.a.mvn(ANY, R0, Op2::r(R0));
                    self.a.mvn(ANY, R1, Op2::r(R1));
                }
                UnOp::Neg if l.float.is_some() => {
                    self.a.dp(Dp::Eor, ANY, R1, R1, Op2::Imm(0x8000_0000));
                }
                UnOp::Neg => {
                    self.a.dp(Dp::Rsb, Flags::Set, R0, R0, Op2::Imm(0));
                    self.a.mov(Flags::Keep, R12, Op2::Imm(0));
                    self.a.dp(Dp::Sbc, ANY, R1, R12, Op2::r(R1));
                }
            }
            return self.store_place(p, R0, R1);
        }
        let ra = self.src(a, R0)?;
        let rd = self.dst(p);
        let mut norm = false;
        match op {
            UnOp::Not if matches!(self.cx.tcx.kind(t), TyKind::Bool) => {
                self.a.dp(Dp::Eor, ANY, rd, ra, Op2::Imm(1));
            }
            UnOp::Not => {
                self.a.mvn(ANY, rd, Op2::r(ra));
                norm = true;
            }
            UnOp::Neg if l.float.is_some() => {
                self.a.dp(Dp::Eor, ANY, rd, ra, Op2::Imm(0x8000_0000));
            }
            UnOp::Neg => {
                self.a.dp(Dp::Rsb, ANY, rd, ra, Op2::Imm(0));
                norm = true;
            }
        }
        self.put(p, rd, norm)
    }

    /// p = a as `to`.
    fn cast(&mut self, p: &Place, k: CastKind, a: &Operand, to: TyId) -> R<()> {
        let ft = self.op_ty(a)?;
        let fl = self.l(ft);
        let tl = self.l(to);
        match k {
            CastKind::IntToInt => {
                if fl.size <= 4 && tl.size <= 4 {
                    let ra = self.src(a, R0)?;
                    let rd = self.dst(p);
                    self.mov(rd, ra);
                    if self.reg_place(p).is_some() {
                        self.norm(rd, to);
                    }
                    return self.put(p, rd, false);
                }
                self.load_op(a, R0, R1)?;
                if tl.size > 4 && fl.size <= 4 {
                    if fl.signed() {
                        self.a.shift(ShiftKind::Asr, ANY, R1, R0, 32);
                    } else {
                        self.a.mov(ANY, R1, Op2::Imm(0));
                    }
                }
            }
            CastKind::IntToFloat => {
                self.load_op(a, R0, R1)?;
                let d = tl.float == Some(FloatTy::F64);
                let name = match (fl.size > 4, fl.signed(), d) {
                    (false, true, false) => "__aeabi_i2f",
                    (false, false, false) => "__aeabi_ui2f",
                    (true, true, false) => "__aeabi_l2f",
                    (true, false, false) => "__aeabi_ul2f",
                    (false, true, true) => "__aeabi_i2d",
                    (false, false, true) => "__aeabi_ui2d",
                    (true, true, true) => "__aeabi_l2d",
                    (true, false, true) => "__aeabi_ul2d",
                };
                self.call_ext(name);
            }
            CastKind::FloatToInt => {
                self.load_op(a, R0, R1)?;
                let it = match self.cx.tcx.kind(to) {
                    TyKind::Int(i) => *i,
                    TyKind::Char => IntTy::U32,
                    TyKind::Bool => IntTy::U8,
                    _ => return Err(err("FloatToInt to a type that is not an integer")),
                };
                let suffix = match it {
                    IntTy::I8 => "i8",
                    IntTy::I16 => "i16",
                    IntTy::I32 | IntTy::Isize => "i32",
                    IntTy::I64 => "i64",
                    IntTy::U8 => "u8",
                    IntTy::U16 => "u16",
                    IntTy::U32 | IntTy::Usize => "u32",
                    IntTy::U64 => "u64",
                };
                let mut name = String::from(if fl.size > 4 { "rs_f64_to_" } else { "rs_f32_to_" });
                name.push_str(suffix);
                self.call_ext(&name);
            }
            CastKind::FloatToFloat => {
                self.load_op(a, R0, R1)?;
                match (fl.size, tl.size) {
                    (4, 8) => self.call_ext("__aeabi_f2d"),
                    (8, 4) => self.call_ext("__aeabi_d2f"),
                    _ => {}
                }
            }
            CastKind::Unsize => {
                self.load_op(a, R0, R1)?;
                if fl.class != Class::Pair {
                    let pt = pointee(self.cx, ft)?;
                    let n = match self.cx.tcx.kind(pt) {
                        TyKind::Array(_, n) => *n,
                        _ => return Err(err("Unsize of a pointer to something that is not an array")),
                    };
                    self.a.mov32(ANY, R1, n);
                }
            }
            CastKind::FnToPtr => match a {
                Operand::Const(Const { kind: ConstKind::FnAddr(f), .. }) => {
                    let s = self.fn_sym(*f)?;
                    self.a.mov_addr(R0, s, 0);
                }
                _ => match self.cx.tcx.kind(ft) {
                    TyKind::FnDef(f, _) => {
                        let s = self.fn_sym(*f)?;
                        self.a.mov_addr(R0, s, 0);
                    }
                    _ => self.load_op(a, R0, R1)?,
                },
            },
            CastKind::PtrToPtr => self.load_op(a, R0, R1)?,
        }
        self.store_place(p, R0, R1)
    }

    // ------------------------------------------------------------------
    // terminators

    fn loc_of(&mut self, sp: Sp) -> Sym {
        let f = self.body.file;
        let (line, col) = self.cx.line_col(f, sp.lo);
        self.cx.loc(f, line, col)
    }

    fn cold_label(&mut self, kind: ColdKind, loc: Sym) -> Label {
        let share = match &kind {
            ColdKind::Bounds => Some(u32::MAX),
            ColdKind::Overflow(k) => Some(*k),
            ColdKind::BoundsOps(..) => None,
        };
        if let Some(key) = share {
            for c in &self.cold {
                let ck = match c.kind {
                    ColdKind::Bounds => Some(u32::MAX),
                    ColdKind::Overflow(k) => Some(k),
                    _ => None,
                };
                if ck == Some(key) && c.loc == loc {
                    return c.label;
                }
            }
        }
        let label = self.a.label();
        self.cold.push(Cold { label, kind, loc });
        label
    }

    fn assert_kind(msg: &AssertKind) -> Option<u32> {
        Some(match msg {
            AssertKind::Overflow(op) => ovf_kind(*op),
            AssertKind::OverflowNeg => OV_NEG,
            AssertKind::DivByZero => OV_DIV_ZERO,
            AssertKind::RemByZero => OV_REM_ZERO,
            AssertKind::Bounds { .. } => return None,
        })
    }

    fn label_of(&self, b: Bb) -> R<Label> {
        self.blocks.get(b.0 as usize).copied().ok_or_else(|| err("block out of range"))
    }

    fn goto(&mut self, b: Bb) -> R<()> {
        let l = self.label_of(b)?;
        self.a.b(l);
        Ok(())
    }

    fn block(&mut self, i: usize) -> R<()> {
        let body = self.body;
        let blk = &body.blocks[i];
        if let Some((last, init)) = blk.stmts.split_last() {
            if let StmtKind::Assign(p, rv) = &last.kind {
                match &blk.term.kind {
                    TermKind::Assert { cond: Operand::Copy(cp) | Operand::Move(cp), expected, msg, target } => {
                        let copy = matches!(blk.term.kind, TermKind::Assert { cond: Operand::Copy(_), .. });
                        for s in init {
                            self.stmt(s)?;
                        }
                        if self.fused_assert(i, p, rv, cp, *expected, msg, blk.term.span, copy)? {
                            return self.goto(*target);
                        }
                        self.stmt(last)?;
                        return self.term(&blk.term);
                    }
                    TermKind::SwitchInt { discr, targets, otherwise } => {
                        if let Some((c, hit, miss)) = self.cmp_switch(p, rv, discr, targets, *otherwise)? {
                            for s in init {
                                self.stmt(s)?;
                            }
                            let Rvalue::BinOp(op, a, b) = rv else { unreachable!() };
                            let cond = self.compare(*op, a, b)?.ok_or_else(|| err("a fused float compare"))?;
                            let _ = c;
                            let next = hit.0 as usize == i + 1;
                            let (hit, miss) = (self.label_of(hit)?, self.label_of(miss)?);
                            if next {
                                self.a.bcond(cond.invert(), miss);
                                self.a.b(hit);
                            } else {
                                self.a.bcond(cond, hit);
                                self.a.b(miss);
                            }
                            return Ok(());
                        }
                    }
                    _ => {}
                }
            }
        }
        for s in &blk.stmts {
            self.stmt(s)?;
        }
        self.term(&blk.term)
    }

    /// `t = a cmp b; switchInt(t)` with t used nowhere else: (unused,
    /// the block when it is true, the block when it is false).
    fn cmp_switch(&mut self, p: &Place, rv: &Rvalue, discr: &Operand, targets: &[(u64, Bb)], otherwise: Bb) -> R<Option<((), Bb, Bb)>> {
        let Rvalue::BinOp(op, a, _) = rv else { return Ok(None) };
        if !is_cmp(*op) || !p.proj.is_empty() || plain_local(discr) != Some(p.local) || targets.len() != 1 {
            return Ok(None);
        }
        if self.uses[p.local.0 as usize] != 2 {
            return Ok(None);
        }
        let t = self.op_ty(a)?;
        if self.l(t).float.is_some() {
            return Ok(None);
        }
        let (v, b) = targets[0];
        Ok(match v {
            0 => Some(((), otherwise, b)),
            1 => Some(((), b, otherwise)),
            _ => None,
        })
    }

    /// Lower `p = rv; assert(cp == expected)` as one compare-and-branch
    /// when it has that shape: true if it did.
    #[allow(clippy::too_many_arguments)]
    fn fused_assert(&mut self, i: usize, p: &Place, rv: &Rvalue, cp: &Place, expected: bool, msg: &AssertKind, span: Sp, copy: bool) -> R<bool> {
        match rv {
            Rvalue::CheckedBinOp(op, a, b) if !expected => {
                let Some(k) = Self::assert_kind(msg) else { return Ok(false) };
                if self.fwd[i] {
                    // the result straight to its place
                    let loc = self.loc_of(span);
                    let cold = self.cold_label(ColdKind::Overflow(k), loc);
                    let t = self.op_ty(a)?;
                    let rd = if self.l(t).size <= 4 { self.dst(p) } else { R0 };
                    self.checked(*op, a, b, Ovf::Branch(cold), rd)?;
                    if self.reg_place(p).is_none() {
                        self.store_place(p, R0, R1)?;
                    }
                    return Ok(true);
                }
                let mut flag = p.clone();
                flag.proj.push(Proj::Field(1));
                if *cp != flag {
                    return Ok(false);
                }
                let loc = self.loc_of(span);
                let cold = self.cold_label(ColdKind::Overflow(k), loc);
                self.checked(*op, a, b, Ovf::Branch(cold), R0)?;
                let dt = self.place_ty(p)?;
                let copy = copy && !self.elided[p.local.0 as usize];
                if copy {
                    self.a.mov(ANY, R3, Op2::Imm(0));
                }
                self.store_checked(p, dt, copy)?;
                Ok(true)
            }
            Rvalue::BinOp(op, a, b) if is_cmp(*op) => {
                if cp != p {
                    return Ok(false);
                }
                let t = self.op_ty(a)?;
                let l = self.l(t);
                if l.float.is_some() || !l.in_regs() || l.class == Class::Pair {
                    return Ok(false);
                }
                if let AssertKind::Bounds { len, index } = msg {
                    // index < len, expected true: cmp index, len; bhs cold
                    if *op == BinOp::Lt && expected && same(a, index) && same(b, len) && l.size <= 4 {
                        let loc = self.loc_of(span);
                        let ra = self.src(a, R0)?;
                        let rb = self.src(b, R1)?;
                        let kind = if ra == R0 && rb == R1 { ColdKind::Bounds } else { ColdKind::BoundsOps(len.clone(), index.clone()) };
                        let cold = self.cold_label(kind, loc);
                        self.a.cmp(ra, Op2::r(rb));
                        self.a.bcond(Cond::Hs, cold);
                        if copy && !self.elided[p.local.0 as usize] {
                            self.a.mov(ANY, R0, Op2::Imm(1));
                            self.store_place(p, R0, R1)?;
                        }
                        return Ok(true);
                    }
                    return Ok(false);
                }
                let Some(k) = Self::assert_kind(msg) else { return Ok(false) };
                let loc = self.loc_of(span);
                let cold = self.cold_label(ColdKind::Overflow(k), loc);
                // x == 0 / x != 0 on a 32-bit value: cbz/cbnz
                if l.size <= 4 && matches!(op, BinOp::Eq | BinOp::Ne) && self.imm_of(b)? == Some(0) {
                    let ra = self.src(a, R0)?;
                    // fails when (x == 0) != expected
                    let fail_on_zero = (*op == BinOp::Eq) != expected;
                    if ra.low() {
                        self.a.cbz(!fail_on_zero, ra, cold);
                    } else {
                        self.a.cmp(ra, Op2::Imm(0));
                        self.a.bcond(if fail_on_zero { Cond::Eq } else { Cond::Ne }, cold);
                    }
                } else {
                    let Some(c) = self.compare(*op, a, b)? else { return Ok(false) };
                    self.a.bcond(if expected { c.invert() } else { c }, cold);
                }
                if copy && !self.elided[p.local.0 as usize] {
                    self.a.mov(ANY, R0, Op2::Imm(expected as u32));
                    self.store_place(p, R0, R1)?;
                }
                Ok(true)
            }
            _ => Ok(false),
        }
    }

    fn term(&mut self, t: &Terminator) -> R<()> {
        match &t.kind {
            TermKind::Goto(b) | TermKind::Drop { target: b, .. } => self.goto(*b),
            TermKind::Return => {
                self.a.b(self.ret_label);
                Ok(())
            }
            TermKind::Unreachable => {
                self.a.udf(0);
                Ok(())
            }
            TermKind::SwitchInt { discr, targets, otherwise } => self.switch(discr, targets, *otherwise),
            TermKind::Assert { cond, expected, msg, target } => {
                let r = match self.reg_of(cond) {
                    Some(r) if r.low() => r,
                    _ => {
                        self.load_op(cond, R0, R1)?;
                        R0
                    }
                };
                let loc = self.loc_of(t.span);
                let kind = match Self::assert_kind(msg) {
                    Some(k) => ColdKind::Overflow(k),
                    None => match msg {
                        AssertKind::Bounds { len, index } => ColdKind::BoundsOps(len.clone(), index.clone()),
                        _ => unreachable!(),
                    },
                };
                let cold = self.cold_label(kind, loc);
                // fail when cond != expected
                self.a.cbz(!*expected, r, cold);
                self.goto(*target)
            }
            TermKind::Call { func, args, dest, target } => {
                self.call(func, args, dest)?;
                match target {
                    Some(b) => self.goto(*b),
                    None => Ok(()),
                }
            }
        }
    }

    fn switch(&mut self, discr: &Operand, targets: &[(u64, Bb)], otherwise: Bb) -> R<()> {
        let t = self.op_ty(discr)?;
        let l = self.l(t);
        let other = self.label_of(otherwise)?;
        let mut labs = Vec::new();
        for &(_, b) in targets {
            labs.push(self.label_of(b)?);
        }
        if l.size > 4 {
            self.load_op(discr, R0, R1)?;
            for (i, &(v, _)) in targets.iter().enumerate() {
                self.a.mov32(ANY, R2, v as u32);
                self.a.mov32(ANY, R3, (v >> 32) as u32);
                self.a.cmp(R0, Op2::r(R2));
                self.a.it(Cond::Eq, &[]);
                self.a.cmp(R1, Op2::r(R3));
                self.a.bcond(Cond::Eq, labs[i]);
            }
            self.a.b(other);
            return Ok(());
        }
        let r = self.src(discr, R0)?;
        // values as the register holds them
        let norm = |v: u64| -> i64 {
            match l.class {
                Class::Int { size, signed: true } if size < 4 => {
                    let sh = 64 - 8 * size as u32;
                    ((v << sh) as i64) >> sh
                }
                Class::Int { signed: true, .. } => v as u32 as i32 as i64,
                _ => v as u32 as i64,
            }
        };
        let vals: Vec<i64> = targets.iter().map(|&(v, _)| norm(v)).collect();
        let (mut lo, mut hi) = (i64::MAX, i64::MIN);
        for &v in &vals {
            lo = lo.min(v);
            hi = hi.max(v);
        }
        let n = vals.len() as i64;
        if n >= 4 && hi - lo < 2 * n + 4 && hi - lo < 1024 {
            // dense: tbb/tbh
            let span = (hi - lo + 1) as u32;
            let mut tab = alloc::vec![other; span as usize];
            for (i, &v) in vals.iter().enumerate().rev() {
                tab[(v - lo) as usize] = labs[i];
            }
            let mut ix = r;
            if lo != 0 {
                self.add_imm(R0, r, (-lo) as i32);
                ix = R0;
            }
            if enc::test_imm_ok(Test::Cmp, span) {
                self.a.cmp(ix, Op2::Imm(span));
            } else {
                self.a.mov32(ANY, R12, span);
                self.a.cmp(ix, Op2::r(R12));
            }
            self.a.bcond(Cond::Hs, other);
            self.a.table(ix, &tab);
            return Ok(());
        }
        for (i, &v) in vals.iter().enumerate() {
            let v = v as u32;
            if v == 0 && r.low() {
                self.a.cbz(false, r, labs[i]);
                continue;
            }
            if enc::test_imm_ok(Test::Cmp, v) {
                self.a.cmp(r, Op2::Imm(v));
            } else {
                self.a.mov32(ANY, R12, v);
                self.a.cmp(r, Op2::r(R12));
            }
            self.a.bcond(Cond::Eq, labs[i]);
        }
        self.a.b(other);
        Ok(())
    }

    fn call(&mut self, func: &Callee, args: &[Operand], dest: &Place) -> R<()> {
        let (params, ret, ext, _div) = self.cx.sig(self.body, func)?;
        if params.len() != args.len() {
            return Err(err("call with the wrong number of arguments"));
        }
        let abi = self.cx.abi(&params, ret, ext);
        // where each aggregate argument's words come from: unaligned ones
        // are copied to the argument scratch area first (r0-r3 are free)
        let mut srcs: Vec<Option<(Reg, i32)>> = Vec::new();
        let mut tmp = self.argtmp;
        let mut lays = Vec::new();
        for (i, op) in args.iter().enumerate() {
            let t = self.op_ty(op)?;
            let l = self.l(t);
            lays.push(l);
            let mem = !l.in_regs() && !matches!(op, Operand::Const(_)) && !abi.args[i].is_empty();
            if mem && l.align < 4 {
                self.op_to(op, l, (SP, tmp))?;
                srcs.push(Some((SP, tmp)));
                tmp += ((l.size + 3) & !3) as i32;
            } else {
                srcs.push(None);
            }
        }
        // stack words (r0, r1 scratch)
        for (i, op) in args.iter().enumerate() {
            let locs = &abi.args[i];
            if !locs.iter().any(|w| matches!(w, WLoc::Stack(_))) {
                continue;
            }
            let l = lays[i];
            if l.in_regs() || matches!(op, Operand::Const(_)) {
                self.load_op(op, R0, R1)?;
                for (w, loc) in locs.iter().enumerate() {
                    if let WLoc::Stack(so) = *loc {
                        self.st(Mem::W, if w == 0 { R0 } else { R1 }, SP, so as i32);
                    }
                }
                continue;
            }
            let (b, o, al) = match srcs[i] {
                Some((b, o)) => (b, o, 4),
                None => {
                    let (Operand::Copy(p) | Operand::Move(p)) = op else { unreachable!() };
                    let (b, o, _) = self.addr_of(p, R1)?;
                    (b, o, l.align)
                }
            };
            for (w, loc) in locs.iter().enumerate() {
                if let WLoc::Stack(so) = *loc {
                    self.load_word(b, o, l.size, al, w as u32, R0);
                    self.st(Mem::W, R0, SP, so as i32);
                }
            }
        }
        // register words, argument by argument: each one's first
        // register is its address scratch
        for (i, op) in args.iter().enumerate() {
            let locs = &abi.args[i];
            let Some(WLoc::Reg(r0)) = locs.first().copied() else { continue };
            let first = reg(r0);
            let l = lays[i];
            if l.in_regs() || matches!(op, Operand::Const(_)) {
                self.load_op(op, first, hi_or(locs, 1))?;
                continue;
            }
            let (b, o, al) = match srcs[i] {
                Some((b, o)) => (b, o, 4),
                None => {
                    let (Operand::Copy(p) | Operand::Move(p)) = op else { unreachable!() };
                    let (b, o, _) = self.addr_of(p, first)?;
                    (b, o, l.align)
                }
            };
            for w in (0..locs.len()).rev() {
                if let WLoc::Reg(r) = locs[w] {
                    self.load_word(b, o, l.size, al, w as u32, reg(r));
                }
            }
        }
        if abi.ret == Ret::Indirect {
            let (b, o, _) = self.addr_of(dest, R0)?;
            self.add_imm(R0, b, o);
        }
        match func {
            Callee::Fn(f) => {
                let s = self.fn_sym(*f)?;
                self.a.bl(s);
            }
            Callee::Ptr(op) => {
                if let Operand::Const(Const { kind: ConstKind::FnAddr(f), .. }) = op {
                    let s = self.fn_sym(*f)?;
                    self.a.bl(s);
                } else if let Some(r) = self.reg_of(op) {
                    self.a.blx(r);
                } else {
                    let Some(l) = plain_local(op) else {
                        return Err(err("a call through a fn pointer that is not in a local"));
                    };
                    let (b, o) = self.local_base(l, R12)?;
                    self.ld(Mem::W, R12, b, o);
                    self.a.blx(R12);
                }
            }
        }
        let dead = dest.proj.is_empty() && self.elided[dest.local.0 as usize];
        if let (Ret::Regs(_), false) = (abi.ret, dead) {
            self.store_place(dest, R0, R1)?;
        }
        Ok(())
    }

    // ------------------------------------------------------------------
    // the function

    fn prologue(&mut self) -> R<()> {
        self.frame.prologue(&mut self.a);
        let body = self.body;
        for i in 0..self.konst.len() {
            if let (Some(c), Some(r)) = (self.konst[i].clone(), self.reg_local(Local(i as u32))) {
                self.load_op(&Operand::Const(c), r, R12)?;
            }
        }
        let params: Vec<TyId> = (1..=body.arg_count).map(|i| body.locals[i as usize].ty).collect();
        let ret_ty = body.locals[0].ty;
        let abi = self.cx.abi(&params, ret_ty, false);
        if self.ret_indirect {
            self.st(Mem::W, R0, SP, self.slots[0]);
        }
        for (i, locs) in abi.args.iter().enumerate() {
            if let Some(rr) = self.reg_local(Local(i as u32 + 1)) {
                let rh = self.his[i + 1];
                for (w, loc) in locs.iter().enumerate() {
                    let Some(dst) = (if w == 0 { Some(rr) } else { rh }) else { continue };
                    match *loc {
                        WLoc::Reg(r) => self.mov(dst, reg(r)),
                        WLoc::Stack(so) => {
                            let inc = self.frame.incoming(so / 4) as i32;
                            self.ld(Mem::W, dst, SP, inc);
                        }
                    }
                }
                continue;
            }
            let slot = self.slots[i + 1];
            for (w, loc) in locs.iter().enumerate() {
                let o = slot + 4 * w as i32;
                match *loc {
                    WLoc::Reg(r) => self.st(Mem::W, reg(r), SP, o),
                    WLoc::Stack(so) => {
                        let inc = self.frame.incoming(so / 4) as i32;
                        self.ld(Mem::W, R12, SP, inc);
                        self.st(Mem::W, R12, SP, o);
                    }
                }
            }
        }
        Ok(())
    }

    fn epilogue_block(&mut self) -> R<()> {
        self.a.bind(self.ret_label);
        if let Ret::Regs(_) = self.ret {
            self.load_op(&Operand::Copy(Place::local(RETURN_PLACE)), R0, R1)?;
        } else if self.ret_indirect {
            // AAPCS: the address of the result comes back in r0
            self.ld(Mem::W, R0, SP, self.slots[0]);
        }
        self.frame.epilogue(&mut self.a);
        Ok(())
    }

    fn cold_blocks(&mut self) -> R<()> {
        let cold = core::mem::take(&mut self.cold);
        for c in cold {
            self.a.bind(c.label);
            match c.kind {
                ColdKind::Bounds => {
                    self.a.mov_addr(R2, c.loc, 0);
                    self.call_ext("rs_panic_bounds");
                }
                ColdKind::BoundsOps(len, index) => {
                    self.load_op(&index, R0, R2)?;
                    self.load_op(&len, R1, R3)?;
                    self.a.mov_addr(R2, c.loc, 0);
                    self.call_ext("rs_panic_bounds");
                }
                ColdKind::Overflow(k) => {
                    self.a.mov(ANY, R0, Op2::Imm(k));
                    self.a.mov_addr(R1, c.loc, 0);
                    self.call_ext("rs_panic_overflow");
                }
            }
        }
        Ok(())
    }
}

/// How many times each local appears in the body (any place, any role).
fn use_counts(body: &Body) -> Vec<u32> {
    let mut u = alloc::vec![0u32; body.locals.len()];
    let mut f = |l: Local, _: Ev| u[l.0 as usize] += 1;
    for b in &body.blocks {
        for s in &b.stmts {
            stmt_events(s, &mut f);
        }
        term_events(&b.term, &mut f);
    }
    u
}

/// The forwarding rewrite: `t = CheckedOp(a, b); assert(!t.1) -> B` with
/// B's only predecessor this block and B starting `z = t.0`, t used
/// nowhere else, becomes `z = CheckedOp(a, b); assert -> B` (B without
/// its first statement). The flags: which blocks were rewritten.
fn forward_checked(body: &mut Body, uses: &[u32]) -> Vec<bool> {
    let nb = body.blocks.len();
    let mut preds = alloc::vec![0u32; nb];
    for b in &body.blocks {
        for s in successors(&b.term) {
            if let Some(p) = preds.get_mut(s.0 as usize) {
                *p += 1;
            }
        }
    }
    let mut fwd = alloc::vec![false; nb];
    for i in 0..nb {
        let (t, target) = {
            let b = &body.blocks[i];
            let Some(Stmt { kind: StmtKind::Assign(tp, Rvalue::CheckedBinOp(..)), .. }) = b.stmts.last() else { continue };
            let TermKind::Assert { cond: Operand::Copy(cp) | Operand::Move(cp), expected: false, target, .. } = &b.term.kind else {
                continue;
            };
            if !tp.proj.is_empty() || cp.local != tp.local || cp.proj != [Proj::Field(1)] {
                continue;
            }
            (tp.local, *target)
        };
        let ti = target.0 as usize;
        if ti == i || ti >= nb || preds[ti] != 1 || uses[t.0 as usize] != 3 {
            continue;
        }
        let z = match body.blocks[ti].stmts.first() {
            Some(Stmt { kind: StmtKind::Assign(z, Rvalue::Use(Operand::Copy(s) | Operand::Move(s))), .. })
                if s.local == t && s.proj == [Proj::Field(0)] && z.local != t =>
            {
                z.clone()
            }
            _ => continue,
        };
        body.blocks[ti].stmts.remove(0);
        let last = body.blocks[i].stmts.last_mut().unwrap();
        if let StmtKind::Assign(p, _) = &mut last.kind {
            *p = z;
        }
        fwd[i] = true;
    }
    fwd
}

/// The locals of fused compares and checks, which no code touches: the
/// bool of `t = a < b` read only by the `switchInt` or `assert` after it
/// (an integer compare), and the `(T, bool)` of a forwarded check.
fn elided(cx: &mut Cx, body: &Body, uses: &[u32], fwd: &[bool]) -> R<Vec<bool>> {
    let mut e = alloc::vec![false; body.locals.len()];
    for b in &body.blocks {
        // a call result nothing reads
        if let TermKind::Call { dest, .. } = &b.term.kind {
            let l = dest.local.0 as usize;
            if dest.proj.is_empty() && uses[l] == 1 && l > body.arg_count as usize {
                e[l] = true;
            }
        }
    }
    for (i, b) in body.blocks.iter().enumerate() {
        let Some(Stmt { kind: StmtKind::Assign(p, rv), .. }) = b.stmts.last() else { continue };
        if fwd[i] {
            if let TermKind::Assert { cond: Operand::Copy(cp) | Operand::Move(cp), .. } = &b.term.kind {
                e[cp.local.0 as usize] = true;
            }
            continue;
        }
        let Rvalue::BinOp(op, a, bo) = rv else { continue };
        if !is_cmp(*op) || !p.proj.is_empty() || uses[p.local.0 as usize] != 2 {
            continue;
        }
        let t = op_ty(cx, body, a)?;
        let l = cx.l(t);
        if l.float.is_some() {
            continue;
        }
        let hit = match &b.term.kind {
            TermKind::SwitchInt { discr, targets, .. } => {
                plain_local(discr) == Some(p.local) && targets.len() == 1 && targets[0].0 <= 1
            }
            TermKind::Assert { cond: Operand::Copy(cp) | Operand::Move(cp), expected, msg, .. } => {
                cp == p
                    && l.in_regs()
                    && l.class != Class::Pair
                    && match msg {
                        AssertKind::Bounds { len, index } => {
                            *op == BinOp::Lt && *expected && same(a, index) && same(bo, len) && l.size <= 4
                        }
                        _ => true,
                    }
            }
            _ => false,
        };
        if hit {
            e[p.local.0 as usize] = true;
        }
    }
    Ok(e)
}

/// Every operand of the body, for rewriting (not a direct callee).
fn operands_mut(body: &mut Body, f: &mut dyn FnMut(&mut Operand)) {
    for b in &mut body.blocks {
        for s in &mut b.stmts {
            if let StmtKind::Assign(_, rv) = &mut s.kind {
                match rv {
                    Rvalue::Use(o) | Rvalue::Repeat(o, _) | Rvalue::UnOp(_, o) | Rvalue::Cast(_, o, _) => f(o),
                    Rvalue::BinOp(_, a, c) | Rvalue::CheckedBinOp(_, a, c) | Rvalue::Subslice(_, _, a, c) => {
                        f(a);
                        f(c);
                    }
                    Rvalue::Aggregate(_, os) => os.iter_mut().for_each(|o| f(o)),
                    Rvalue::Ref(..) | Rvalue::Discriminant(_) | Rvalue::Len(_) => {}
                }
            }
        }
        match &mut b.term.kind {
            TermKind::SwitchInt { discr, .. } => f(discr),
            TermKind::Call { args, .. } => args.iter_mut().for_each(|o| f(o)),
            TermKind::Assert { cond, msg, .. } => {
                f(cond);
                if let AssertKind::Bounds { len, index } = msg {
                    f(len);
                    f(index);
                }
            }
            _ => {}
        }
    }
}

/// Constant addresses (`&rs_stdout`, a spec, a fn address) used at least
/// twice become pseudo-locals, defined at entry like arguments, so the
/// allocator can keep each one in a register for as long as it is
/// needed: one movw/movt pair instead of one per use. The constant of
/// each pseudo-local.
fn hoist_consts(cx: &mut Cx, body: &mut Body) -> Vec<Option<Const>> {
    let mut seen: Vec<(Const, u32)> = Vec::new();
    operands_mut(body, &mut |o| {
        if let Operand::Const(c @ Const { kind: ConstKind::DataAddr(_) | ConstKind::FnAddr(_), .. }) = o {
            match seen.iter_mut().find(|(k, _)| k == c) {
                Some((_, n)) => *n += 1,
                None => seen.push((c.clone(), 1)),
            }
        }
    });
    let mut konst = alloc::vec![None; body.locals.len()];
    let mut map: Vec<(Const, Local)> = Vec::new();
    for (c, n) in seen {
        if n < 2 || cx.l(c.ty).size != 4 {
            continue;
        }
        let l = Local(body.locals.len() as u32);
        body.locals.push(LocalDecl { ty: c.ty, kind: LocalKind::Temp, mutable: false, name: None, span: Sp::default() });
        konst.push(Some(c.clone()));
        map.push((c, l));
    }
    if !map.is_empty() {
        operands_mut(body, &mut |o| {
            if let Operand::Const(c) = o {
                if let Some((_, l)) = map.iter().find(|(k, _)| k == c) {
                    *o = Operand::Copy(Place::local(*l));
                }
            }
        });
    }
    konst
}

/// The registers locals may live in, low ones first.
const POOL: [Reg; 8] = [R4, R5, R6, R7, Reg::R8, Reg::R9, Reg::R10, Reg::R11];

/// Lower one body to code.
fn lower_body(cx: &mut Cx, body: &Body, opts: &CgOpts) -> R<crate::codegen::thumb::asm::Code> {
    let mut body = body.clone();
    let uses0 = use_counts(&body);
    let fwd = forward_checked(&mut body, &uses0);
    let konst = if opts.regalloc { hoist_consts(cx, &mut body) } else { alloc::vec![None; body.locals.len()] };
    let uses = use_counts(&body);
    let body = &body;
    let elided = elided(cx, body, &uses, &fwd)?;
    let ret_ty = body.locals.first().ok_or_else(|| err("a body without a return place"))?.ty;
    let params: Vec<TyId> = (1..=body.arg_count).map(|i| body.locals[i as usize].ty).collect();
    let abi = cx.abi(&params, ret_ty, false);
    let ret_indirect = abi.ret == Ret::Indirect;
    // registers
    let mut regs = alloc::vec![None; body.locals.len()];
    let mut his = alloc::vec![None; body.locals.len()];
    if opts.regalloc {
        let addressed = addressed(body);
        let mut cand = alloc::vec![false; body.locals.len()];
        let mut width = alloc::vec![1u8; body.locals.len()];
        for (i, d) in body.locals.iter().enumerate() {
            let l = cx.l(d.ty);
            // 8-byte integers gain nothing in registers while every use
            // copies them to r0-r3; a fat pointer's halves are used in
            // place (the base of `*s`, `Len(*s)`)
            let fits = matches!(l.class, Class::Int { size, .. } if size <= 4) || l.class == Class::Pair;
            cand[i] = !addressed[i] && !elided[i] && fits && !(i == 0 && ret_indirect);
            width[i] = if l.size > 4 { 2 } else { 1 };
        }
        // a register saves a load or store per use; a constant one saves
        // a movw/movt pair (8 bytes) per use
        let weight: Vec<u32> = (0..body.locals.len())
            .map(|i| uses[i] * if konst[i].is_some() { 4 } else { width[i] as u32 })
            .collect();
        (regs, his) = allocate(body, &cand, &width, &weight, &POOL);
    }
    let mut saved = 0u16;
    for r in regs.iter().chain(his.iter()).flatten() {
        saved |= r.bit();
    }
    // outgoing stack arguments: the largest call's; the argument
    // scratch for unaligned aggregates: the largest call's
    let mut out = 0;
    let mut tmp = 0;
    for b in &body.blocks {
        if let TermKind::Call { func, args, .. } = &b.term.kind {
            let (ps, r, ext, _) = cx.sig(body, func)?;
            out = out.max(cx.abi(&ps, r, ext).stack);
            let mut t = 0;
            for &p in &ps {
                let l = cx.l(p);
                if !l.in_regs() && l.align < 4 && !l.zst() {
                    t += (l.size + 3) & !3;
                }
            }
            let _ = args;
            tmp = tmp.max(t);
        }
    }
    let argtmp = ((out + 7) & !7) as i32;
    let mut off = (argtmp as u32 + tmp + 7) & !7;
    let mut slots = Vec::with_capacity(body.locals.len());
    for (i, d) in body.locals.iter().enumerate() {
        let l = cx.l(d.ty);
        if i == 0 && ret_indirect {
            slots.push(off as i32);
            off += 4;
            continue;
        }
        let unused = elided[i] || (uses[i] == 0 && i > body.arg_count as usize);
        if l.zst() || l.class == Class::Unsized || regs[i].is_some() || unused || konst[i].is_some() {
            slots.push(0);
            continue;
        }
        let al = l.align.max(4);
        off = (off + al - 1) & !(al - 1);
        slots.push(off as i32);
        off += (l.size + 3) & !3;
    }
    let frame = Frame::new(saved, off - out, out, true);
    let mut a = Asm::new();
    let blocks: Vec<Label> = (0..body.blocks.len()).map(|_| a.label()).collect();
    let ret_label = a.label();
    let mut fx = Fx {
        cx,
        body,
        a,
        blocks,
        ret_label,
        slots,
        regs,
        his,
        fwd,
        uses,
        konst,
        elided,
        argtmp,
        ret_indirect,
        ret: abi.ret,
        frame,
        cold: Vec::new(),
    };
    fx.prologue()?;
    for i in 0..body.blocks.len() {
        let l = fx.blocks[i];
        fx.a.bind(l);
        fx.block(i)?;
    }
    fx.epilogue_block()?;
    fx.cold_blocks()?;
    Ok(fx.a.finish())
}

/// The 64-bit multiply-with-overflow helpers `__rsc_mulo_u64` and
/// `__rsc_mulo_i64`: r0:r1 * r2:r3 -> r0:r1 the product, r2 = 1 when it
/// overflowed. Emitted into the object when used.
fn mulo_helpers(cx: &mut Cx) {
    let Some(&(_, us)) = cx.ext.iter().find(|(n, _)| n == "__rsc_mulo_u64") else {
        if let Some(&(_, is)) = cx.ext.iter().find(|(n, _)| n == "__rsc_mulo_i64") {
            let us = cx.obj.declare(b"__rsc_mulo_u64", Bind::Local);
            emit_mulo_u64(cx, us);
            emit_mulo_i64(cx, is, us);
        }
        return;
    };
    emit_mulo_u64(cx, us);
    if let Some(&(_, is)) = cx.ext.iter().find(|(n, _)| n == "__rsc_mulo_i64") {
        emit_mulo_i64(cx, is, us);
    }
}

fn emit_mulo_u64(cx: &mut Cx, sym: Sym) {
    // a = ah:al, b = bh:bl. Overflow if ah && bh, or ah*bl or al*bh has a
    // high word, or adding the cross terms to hi(al*bl) carries.
    let mut a = Asm::new();
    let ovf = a.label();
    let done = a.label();
    a.push(R4.bit() | R5.bit() | R6.bit() | LR.bit());
    a.mov(ANY, R6, Op2::Imm(0)); // flag
    // ah && bh
    a.cmp(R1, Op2::Imm(0));
    a.it(Cond::Ne, &[]);
    a.cmp(R3, Op2::Imm(0));
    a.bcond(Cond::Ne, ovf);
    // r4:r5 = ah*bl ; overflow if r5
    a.mull(Mull::Umull, R4, R5, R1, R2);
    a.cbz(true, R5, ovf);
    // r12:lr = al*bh ; overflow if lr
    a.mull(Mull::Umull, R12, LR, R0, R3);
    a.cmp(LR, Op2::Imm(0));
    a.bcond(Cond::Ne, ovf);
    a.dp(Dp::Add, Flags::Set, R4, R4, Op2::r(R12));
    a.bcond(Cond::Hs, ovf);
    // r0:r1 = al*bl; hi += cross
    a.mull(Mull::Umull, R0, R1, R0, R2);
    a.dp(Dp::Add, Flags::Set, R1, R1, Op2::r(R4));
    a.bcond(Cond::Lo, done);
    a.bind(ovf);
    // r0:r1 is not the product here: the caller panics
    a.mov(ANY, R6, Op2::Imm(1));
    a.bind(done);
    a.mov(ANY, R2, Op2::r(R6));
    a.pop(R4.bit() | R5.bit() | R6.bit() | Reg::PC.bit());
    cx.obj.define_fn(sym, a.finish(), 4);
}

fn emit_mulo_i64(cx: &mut Cx, sym: Sym, u: Sym) {
    // |a| * |b| unsigned with overflow, then the sign; the result fits
    // when it is < 2^63, or == 2^63 and negative.
    let mut a = Asm::new();
    let pa = a.label();
    let pb = a.label();
    let pos = a.label();
    let out = a.label();
    a.push(R4.bit() | R5.bit() | R6.bit() | LR.bit());
    a.dp(Dp::Eor, ANY, R4, R1, Op2::r(R3)); // sign of the result in bit 31
    a.cmp(R1, Op2::Imm(0));
    a.bcond(Cond::Ge, pa);
    a.dp(Dp::Rsb, Flags::Set, R0, R0, Op2::Imm(0));
    a.mov(Flags::Keep, R12, Op2::Imm(0));
    a.dp(Dp::Sbc, ANY, R1, R12, Op2::r(R1));
    a.bind(pa);
    a.cmp(R3, Op2::Imm(0));
    a.bcond(Cond::Ge, pb);
    a.dp(Dp::Rsb, Flags::Set, R2, R2, Op2::Imm(0));
    a.mov(Flags::Keep, R12, Op2::Imm(0));
    a.dp(Dp::Sbc, ANY, R3, R12, Op2::r(R3));
    a.bind(pb);
    a.bl(u);
    a.mov(ANY, R5, Op2::r(R2)); // unsigned overflow
    // negate the product when the sign is negative
    a.cmp(R4, Op2::Imm(0));
    a.bcond(Cond::Ge, pos);
    a.dp(Dp::Rsb, Flags::Set, R0, R0, Op2::Imm(0));
    a.mov(Flags::Keep, R12, Op2::Imm(0));
    a.dp(Dp::Sbc, ANY, R1, R12, Op2::r(R1));
    // negative result: must be <= 0 (sign bit set, or zero)
    a.dp(Dp::Orr, ANY, R6, R0, Op2::r(R1));
    a.cbz(false, R6, out);
    a.cmp(R1, Op2::Imm(0));
    a.it(Cond::Ge, &[]);
    a.mov(ANY, R5, Op2::Imm(1));
    a.b(out);
    a.bind(pos);
    // positive result: sign bit clear
    a.cmp(R1, Op2::Imm(0));
    a.it(Cond::Lt, &[]);
    a.mov(ANY, R5, Op2::Imm(1));
    a.bind(out);
    a.mov(ANY, R2, Op2::r(R5));
    a.pop(R4.bit() | R5.bit() | R6.bit() | Reg::PC.bit());
    cx.obj.define_fn(sym, a.finish(), 4);
}

/// Code generation options.
#[derive(Clone, Copy, Debug)]
pub struct CgOpts {
    /// Keep scalar locals in registers (linear scan); off: every local
    /// in a frame slot (lowering v0, `-Z regalloc=off`).
    pub regalloc: bool,
    /// Lower through the LIR (virtual registers, `-Z regalloc=lir`)
    /// where it handles the function, else as `regalloc` says.
    pub lir: bool,
}

impl Default for CgOpts {
    fn default() -> CgOpts {
        CgOpts { regalloc: true, lir: false }
    }
}

/// Lower one body through the LIR: None when it isn't handled yet.
fn lower_body_lir(cx: &mut Cx, body: &Body) -> R<Option<crate::codegen::thumb::asm::Code>> {
    let mut f = match isel::select(cx, body) {
        Ok(f) => f,
        Err(e) if isel::unsupported(&e) => return Ok(None),
        Err(e) => return Err(e),
    };
    let mut reserve = false;
    loop {
        let regs = lir::allocate(&mut f, reserve)?;
        match lir::emit(cx, &f, &regs, reserve) {
            Err(e) if !reserve && e.contains("reserved r12") => reserve = true,
            r => return r.map(Some),
        }
    }
}

/// What [`compile`] reports about the object.
#[derive(Clone, Copy, Debug, Default)]
pub struct Stats {
    pub text: u32,
    pub functions: u32,
    /// of them, lowered through the LIR
    pub lir_functions: u32,
}

/// Code generation for a crate, one body at a time, so bodies needn't
/// all be kept until the end: [`Session::add_body`] lowers a body into
/// the object as soon as it is built. The functions and data of the
/// `Tcx` are declared lazily, as they appear (sema adds strings, `rs_loc`
/// records, specs and synthesized functions as it goes, and a
/// synthesized function's body can come after its callers').
pub struct Session {
    opts: CgOpts,
    lay: Layouts,
    obj: Obj,
    fns: Vec<Sym>,
    data: Vec<Sym>,
    ext: Vec<(String, Sym)>,
    files: Vec<Option<Sym>>,
    locs: Vec<((u32, u32, u32), Sym)>,
    defined: Vec<bool>,
    stats: Stats,
}

impl Session {
    pub fn new(opts: &CgOpts) -> Session {
        Session {
            opts: *opts,
            lay: Layouts::new(),
            obj: Obj::in_memory(),
            fns: Vec::new(),
            data: Vec::new(),
            ext: Vec::new(),
            files: Vec::new(),
            locs: Vec::new(),
            defined: Vec::new(),
            stats: Stats::default(),
        }
    }

    /// The crate context, with the session's state moved in (and back
    /// out by [`Session::put`]).
    fn take<'t>(&mut self, tcx: &'t mut Tcx, srcs: &'t [&'t [u8]]) -> Cx<'t> {
        Cx {
            tcx,
            lay: core::mem::take(&mut self.lay),
            obj: core::mem::replace(&mut self.obj, Obj::in_memory()),
            srcs,
            fns: core::mem::take(&mut self.fns),
            data: core::mem::take(&mut self.data),
            ext: core::mem::take(&mut self.ext),
            files: core::mem::take(&mut self.files),
            locs: core::mem::take(&mut self.locs),
        }
    }

    fn put(&mut self, cx: Cx) {
        self.lay = cx.lay;
        self.obj = cx.obj;
        self.fns = cx.fns;
        self.data = cx.data;
        self.ext = cx.ext;
        self.files = cx.files;
        self.locs = cx.locs;
    }

    /// Declare the functions and data added to the Tcx since last time.
    fn declare_new(cx: &mut Cx) {
        while cx.fns.len() < cx.tcx.fns.len() {
            let i = cx.fns.len();
            let f = &cx.tcx.fns[i];
            let s = match f.kind {
                FnKind::Extern => {
                    let name = f.symbol.clone();
                    cx.ext(&name)
                }
                FnKind::Local => {
                    let global = cx.tcx.lang.entry == Some(FnId(i as u32));
                    cx.obj.declare(f.symbol.as_bytes(), if global { Bind::Global } else { Bind::Local })
                }
            };
            cx.fns.push(s);
        }
        while cx.data.len() < cx.tcx.data.len() {
            let d = cx.tcx.data[cx.data.len()].clone();
            let s = match d {
                DataDef::Bytes(b) => {
                    let s = cx.obj.declare(b"", Bind::Local);
                    cx.obj.define_data(s, Sec::Rodata, &b, 1);
                    s
                }
                DataDef::Loc { file, line, col } => cx.loc(file, line, col),
                DataDef::Spec { fill, width, precision, flags, align, ty } => {
                    let s = cx.obj.declare(b"", Bind::Local);
                    let mut rec = [0u8; 16];
                    rec[0..4].copy_from_slice(&fill.to_le_bytes());
                    rec[4..8].copy_from_slice(&width.to_le_bytes());
                    rec[8..12].copy_from_slice(&precision.to_le_bytes());
                    rec[12] = flags;
                    rec[13] = align;
                    rec[14] = ty;
                    cx.obj.define_data(s, Sec::Rodata, &rec, 4);
                    s
                }
                DataDef::Extern(name) => cx.ext(&name),
            };
            cx.data.push(s);
        }
    }

    /// Lower one body into the object. `srcs[i]` is the text of
    /// `FileId(i)`, for panic columns in chars (empty: columns in bytes).
    pub fn add_body(&mut self, tcx: &mut Tcx, body: &Body, srcs: &[&[u8]]) -> Result<(), String> {
        let opts = self.opts;
        let mut cx = self.take(tcx, srcs);
        Self::declare_new(&mut cx);
        let r = Self::lower_one(&mut cx, body, &opts, &mut self.defined, &mut self.stats);
        self.put(cx);
        r
    }

    fn lower_one(cx: &mut Cx, b: &Body, opts: &CgOpts, defined: &mut Vec<bool>, stats: &mut Stats) -> R<()> {
        let i = b.func.0 as usize;
        if i >= cx.fns.len() || cx.tcx.fns[i].kind != FnKind::Local {
            return Err(err("a body for a function that is not local"));
        }
        if defined.len() <= i {
            defined.resize(i + 1, false);
        }
        if defined[i] {
            return Err(err("two bodies for one function"));
        }
        let lir = if opts.lir { lower_body_lir(cx, b) } else { Ok(None) };
        let code = lir
            .and_then(|c| match c {
                Some(c) => {
                    stats.lir_functions += 1;
                    Ok(c)
                }
                None => lower_body(cx, b, opts),
            })
            .map_err(|mut e| {
                e.push_str(" (in ");
                e.push_str(&cx.tcx.fns[i].symbol);
                e.push(')');
                e
            })?;
        let sym = cx.fns[i];
        cx.obj.define_fn(sym, code, 2);
        defined[i] = true;
        stats.functions += 1;
        Ok(())
    }

    /// Check that every local function has a body, add the helpers the
    /// code uses, and write the object.
    pub fn finish(mut self, tcx: &mut Tcx) -> Result<(Vec<u8>, Stats), String> {
        let mut cx = self.take(tcx, &[]);
        Self::declare_new(&mut cx);
        for (i, f) in cx.tcx.fns.iter().enumerate() {
            if f.kind == FnKind::Local && !self.defined.get(i).copied().unwrap_or(false) {
                let mut e = err("no body for ");
                e.push_str(&f.symbol);
                return Err(e);
            }
        }
        if let Some(e) = cx.tcx.lang.entry {
            if let Some(&s) = cx.fns.get(e.0 as usize) {
                cx.obj.set_bind(s, Bind::Global);
            }
        }
        mulo_helpers(&mut cx);
        let mut stats = self.stats;
        stats.text = cx.obj.text_len();
        Ok((cx.obj.to_vec(), stats))
    }
}

/// Compile the crate: one object with every body (a [`Session`] fed all
/// of them). `srcs[i]` is the text of `FileId(i)`. Every `FnKind::Local`
/// function must have a body.
pub fn compile(tcx: &mut Tcx, bodies: &[Body], srcs: &[&[u8]], opts: &CgOpts) -> Result<(Vec<u8>, Stats), String> {
    let mut s = Session::new(opts);
    for b in bodies {
        s.add_body(tcx, b, srcs)?;
    }
    s.finish(tcx)
}
