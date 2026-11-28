//! IR to Thumb-2: lowering v0 (plan 3.3, 3.4). Owner: workstream F.
//!
//! [`compile`] turns the crate's IR bodies into one relocatable object.
//!
//! # Lowering v0
//!
//! There is no register allocator yet (M4): every local lives in a frame
//! slot, and each statement loads what it reads into registers, computes,
//! and stores. Registers have fixed jobs inside a statement:
//!
//! | | |
//! |---|---|
//! | r0-r3 | operand values; call arguments and results |
//! | r4 | the destination's address (and the overflow flag of an unfused `CheckedBinOp`) |
//! | r5 | a source's address |
//! | r6, r7 | memory copies, outgoing stack words |
//! | r12, lr | index and constant scratch while computing an address |
//!
//! Every function pushes `{r4-r7, lr}` (one 16-bit `push`, so it costs
//! stack, not code). Slots are `sp`-relative above the outgoing argument
//! area, 4-aligned (8 for 8-aligned types) and word-rounded, so a whole
//! local can be moved as words; a place inside one is accessed with its
//! own size and alignment. Values in registers are normalized: narrow
//! signed integers sign-extended, unsigned ones zero-extended, so 32-bit
//! compares and arithmetic work on them; stores truncate.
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
use crate::codegen::thumb::asm::{Asm, Label};
use crate::codegen::thumb::enc::{self, Addr, Dp, Ext, Mem, Mull, Test};
use crate::codegen::thumb::frame::Frame;
use crate::codegen::thumb::{Cond, Flags, Op2, Reg, Shift, ShiftKind};
use crate::codegen::Sym;
use crate::diag::FileId;
use crate::ir::*;
use crate::syntax::ast::Sp;
use crate::ty::{DataDef, FloatTy, FnId, FnKind, IntTy, TyId, TyKind, Tcx};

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

/// The registers every function saves: r4-r7 and lr.
const SAVED: u16 = 0x00f0;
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
            Proj::Index(_) => t = elem_ty(cx, t)?,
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
/// materialized in r4.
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

impl<'c, 't> Fx<'c, 't> {
    // ------------------------------------------------------------------
    // memory helpers

    fn ldst(&mut self, load: bool, m: Mem, rt: Reg, base: Reg, off: i32) {
        let ok = if load { self.a.ldr(m, rt, Addr::Off(base, off)) } else { self.a.str(m, rt, Addr::Off(base, off)) };
        if !ok {
            debug_assert!(base != LR);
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
                // 8 bytes: lo first unless lo is the base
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
    /// base+off into `rd`, bytes past the end zero (r12 is scratch).
    fn load_word(&mut self, base: Reg, off: i32, size: u32, align: u32, w: u32, rd: Reg) {
        let o = off + 4 * w as i32;
        let n = (size - 4 * w).min(4);
        if align >= 4 {
            self.ld(Mem::W, rd, base, o);
            return;
        }
        let step = if align >= 2 && n % 2 == 0 { 2 } else { 1 };
        let m = if step == 2 { Mem::H } else { Mem::B };
        self.ld(m, rd, base, o);
        let mut k = step;
        while k < n {
            self.ld(m, R12, base, o + k as i32);
            self.a.dp(Dp::Orr, ANY, rd, rd, Op2::Reg(R12, Shift { kind: ShiftKind::Lsl, amt: (8 * k) as u8 }));
            k += step;
        }
    }

    /// Store word `w` of `rs` into a `size`-byte object (inverse of load_word).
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

    /// Copy `size` bytes from s to d (non-overlapping or identical).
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
            self.ld(m, R6, s.0, s.1 + k as i32);
            self.st(m, R6, d.0, d.1 + k as i32);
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

    fn local_base(&mut self, l: Local, rd: Reg) -> R<(Reg, i32)> {
        let i = l.0 as usize;
        let off = *self.slots.get(i).ok_or_else(|| err("local out of range"))?;
        if i == 0 && self.ret_indirect {
            self.ld(Mem::W, rd, SP, off);
            return Ok((rd, 0));
        }
        Ok((SP, off))
    }

    /// The address of a place: (base, offset, type). Uses rd, r12, lr.
    fn addr_of(&mut self, p: &Place, rd: Reg) -> R<(Reg, i32, TyId)> {
        let (mut base, mut off) = self.local_base(p.local, rd)?;
        let mut t = self.body.locals[p.local.0 as usize].ty;
        let mut v = None;
        for pr in &p.proj {
            match *pr {
                Proj::Deref => {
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
                Proj::Index(ix) => {
                    let e = elem_ty(self.cx, t)?;
                    let es = self.l(e).size;
                    let (ib, io) = self.local_base(ix, R12)?;
                    self.ld(Mem::W, R12, ib, io);
                    self.add_imm(rd, base, off);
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

    /// Load a register-class operand into lo (and hi). Source addresses
    /// use r5.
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
                let (b, o, t) = self.addr_of(p, R5)?;
                let l = self.l(t);
                if l.zst() {
                    return Ok(());
                }
                if !l.in_regs() {
                    if l.size <= 8 {
                        // a small aggregate as words
                        self.load_word(b, o, l.size, l.align, 0, lo);
                        if l.size > 4 {
                            self.load_word(b, o, l.size, l.align, 1, hi);
                        }
                        return Ok(());
                    }
                    return Err(err("an aggregate operand where a scalar was expected"));
                }
                self.load_scalar(l, b, o, lo, hi);
            }
        }
        Ok(())
    }

    /// Store r0 (and r1) into a place of a register-class type, or the
    /// words of a small aggregate. Uses r4.
    fn store_place(&mut self, p: &Place, lo: Reg, hi: Reg) -> R<()> {
        let (b, o, t) = self.addr_of(p, R4)?;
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

    /// Write operand `op` (of type with layout `l`) to d.
    fn op_to(&mut self, op: &Operand, l: L, d: (Reg, i32)) -> R<()> {
        if l.zst() {
            return Ok(());
        }
        if l.in_regs() || matches!(op, Operand::Const(_)) {
            self.load_op(op, R0, R1)?;
            if l.in_regs() {
                self.store_scalar(l, d.0, d.1, R0, R1);
            } else {
                self.store_word(d.0, d.1, l.size, l.align, 0, R0);
                if l.size > 4 {
                    self.store_word(d.0, d.1, l.size, l.align, 1, R1);
                }
            }
            return Ok(());
        }
        let (Operand::Copy(p) | Operand::Move(p)) = op else { unreachable!() };
        let (sb, so, _) = self.addr_of(p, R5)?;
        self.copy_mem(d, (sb, so), l.size, l.align);
        Ok(())
    }

    // ------------------------------------------------------------------
    // statements

    fn stmt(&mut self, s: &Stmt) -> R<()> {
        match &s.kind {
            StmtKind::Assign(p, rv) => self.assign(p, rv),
            StmtKind::SetDiscriminant(p, v) => {
                let (b, o, t) = self.addr_of(p, R4)?;
                self.set_discr(t, *v, b, o)
            }
            StmtKind::StorageLive(_) | StmtKind::StorageDead(_) | StmtKind::FakeRead(_) | StmtKind::Nop => Ok(()),
        }
    }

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
                    self.load_op(op, R0, R1)?;
                    return self.store_place(p, R0, R1);
                }
                let (b, o, _) = self.addr_of(p, R4)?;
                self.op_to(op, dl, (b, o))
            }
            Rvalue::Ref(_, q) => {
                self.ref_of(q)?;
                self.store_place(p, R0, R1)
            }
            Rvalue::Repeat(op, n) => self.repeat(p, dl, op, *n),
            Rvalue::BinOp(op, a, b) => {
                self.binop(*op, a, b)?;
                self.store_place(p, R0, R1)
            }
            Rvalue::CheckedBinOp(op, a, b) => {
                self.checked(*op, a, b, Ovf::Flag)?;
                self.store_checked(p, dt, true)
            }
            Rvalue::UnOp(op, a) => {
                self.unop(*op, a)?;
                self.store_place(p, R0, R1)
            }
            Rvalue::Cast(k, a, to) => {
                self.cast(*k, a, *to)?;
                self.store_place(p, R0, R1)
            }
            Rvalue::Aggregate(k, ops) => self.aggregate(p, dt, k, ops),
            Rvalue::Discriminant(q) => {
                self.discriminant(q)?;
                if dl.size > 4 {
                    self.a.shift(ShiftKind::Asr, ANY, R1, R0, 32);
                }
                self.store_place(p, R0, R1)
            }
            Rvalue::Len(q) => {
                self.len(q, R0)?;
                self.store_place(p, R0, R1)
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
            // &*fat: the fat pointer itself
            let Some((Proj::Deref, pre)) = q.proj.split_last() else {
                return Err(err("a reference to an unsized place that is not a deref"));
            };
            let pre = Place { local: q.local, proj: pre.to_vec() };
            let (b, o, _) = self.addr_of(&pre, R5)?;
            self.ld(Mem::W, R0, b, o);
            self.ld(Mem::W, R1, b, o + 4);
            return Ok(());
        }
        let (b, o, _) = self.addr_of(q, R5)?;
        self.add_imm(R0, b, o);
        Ok(())
    }

    fn len(&mut self, q: &Place, rd: Reg) -> R<()> {
        let qt = self.place_ty(q)?;
        if let TyKind::Array(_, n) = self.cx.tcx.kind(qt) {
            let n = *n;
            self.a.mov32(ANY, rd, n);
            return Ok(());
        }
        let Some((Proj::Deref, pre)) = q.proj.split_last() else {
            return Err(err("Len of a place that is neither an array nor a deref of a slice"));
        };
        let pre = Place { local: q.local, proj: pre.to_vec() };
        let (b, o, _) = self.addr_of(&pre, R5)?;
        self.ld(Mem::W, rd, b, o + 4);
        Ok(())
    }

    fn subslice(&mut self, q: &Place, start: &Operand, end: &Operand) -> R<()> {
        self.load_op(start, R2, R3)?;
        self.load_op(end, R3, R1)?;
        let qt = self.place_ty(q)?;
        let e = elem_ty(self.cx, qt)?;
        let es = self.l(e).size;
        let (b, o, _) = self.addr_of(q, R5)?;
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
        let (b, o, _) = self.addr_of(p, R4)?;
        if n <= 4 {
            for i in 0..n {
                self.op_to(op, el, (b, o + (i * es) as i32))?;
            }
            return Ok(());
        }
        self.add_imm(R4, b, o);
        self.add_imm(R7, R4, (n * es) as i32);
        let top = self.a.label();
        if el.in_regs() {
            self.load_op(op, R0, R1)?;
            self.a.bind(top);
            self.store_scalar(el, R4, 0, R0, R1);
        } else {
            self.a.bind(top);
            self.op_to(op, el, (R4, 0))?;
        }
        self.add_imm(R4, R4, es as i32);
        self.a.cmp(R4, Op2::r(R7));
        self.a.bcond(Cond::Lo, top);
        Ok(())
    }

    fn aggregate(&mut self, p: &Place, dt: TyId, k: &AggKind, ops: &[Operand]) -> R<()> {
        // the base stays in r4 (or is sp): operands load through r5
        let (b, o, _) = self.addr_of(p, R4)?;
        let v = match k {
            AggKind::Adt(_, v, _) => Some(*v),
            _ => None,
        };
        for (i, op) in ops.iter().enumerate() {
            let (fo, ft) = match k {
                AggKind::Array(e) => {
                    let es = self.l(*e).size;
                    (es * i as u32, *e)
                }
                _ => (self.cx.field_off(dt, v, i as u32)?, self.cx.field_ty(dt, v, i as u32)?),
            };
            let fl = self.l(ft);
            self.op_to(op, fl, (b, o + fo as i32))?;
        }
        if let Some(v) = v {
            self.set_discr(dt, v, b, o)?;
        }
        Ok(())
    }

    /// r0 = the discriminant of q (sign- or zero-extended from the tag).
    fn discriminant(&mut self, q: &Place) -> R<()> {
        let (b, o, t) = self.addr_of(q, R5)?;
        let l = self.l(t);
        match l.tag {
            Some((ts, signed)) => self.ld(Self::scalar_mem(ts as u32, signed), R0, b, o),
            None => {
                let d = match self.cx.tcx.kind(t) {
                    TyKind::Adt(a, _) => self.cx.tcx.adt(*a).variants.first().map_or(0, |v| v.discr),
                    _ => return Err(err("Discriminant of a type that is not an enum")),
                };
                self.a.mov32(ANY, R0, d as u32);
            }
        }
        Ok(())
    }

    /// Store the result of a CheckedBinOp (r0, r1) and, when `flag`, the
    /// overflow flag in r4.
    fn store_checked(&mut self, p: &Place, dt: TyId, flag: bool) -> R<()> {
        let rt = self.cx.field_ty(dt, None, 0)?;
        let rl = self.l(rt);
        let fo = self.cx.field_off(dt, None, 1)? as i32;
        let r0o = self.cx.field_off(dt, None, 0)? as i32;
        // r4 may hold the flag: address through r5
        let (b, o, _) = self.addr_of(p, R5)?;
        self.store_scalar(rl, b, o + r0o, R0, R1);
        if flag {
            self.st(Mem::B, R4, b, o + fo);
        }
        Ok(())
    }

    // ------------------------------------------------------------------
    // arithmetic

    fn call_ext(&mut self, name: &str) {
        let s = self.cx.ext(name);
        self.a.bl(s);
    }

    /// Load a into r0(:r1) and b into r2(:r3), or b as an immediate when
    /// `imm` accepts it.
    fn load2(&mut self, a: &Operand, b: &Operand, imm: &dyn Fn(u32) -> bool) -> R<Option<u32>> {
        self.load_op(a, R0, R1)?;
        if let Some(v) = self.imm_of(b)? {
            if imm(v) {
                return Ok(Some(v));
            }
        }
        self.load_op(b, R2, R3)?;
        Ok(None)
    }

    fn op2(v: Option<u32>) -> Op2 {
        match v {
            Some(v) => Op2::Imm(v),
            None => Op2::r(R2),
        }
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
            let v = self.load2(a, b, &|v| enc::test_imm_ok(Test::Cmp, v))?;
            self.a.cmp(R0, Self::op2(v));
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

    /// r0(:r1) = a op b (wrapping).
    fn binop(&mut self, op: BinOp, a: &Operand, b: &Operand) -> R<()> {
        if matches!(op, BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge) {
            if let Some(c) = self.compare(op, a, b)? {
                self.set_cond(c, R0);
            }
            return Ok(());
        }
        let t = self.op_ty(a)?;
        let l = self.l(t);
        if let Some(f) = l.float {
            return self.fbinop(op, a, b, f);
        }
        let s = l.signed();
        if l.size <= 4 {
            let bits = l.size * 8;
            match op {
                BinOp::Add | BinOp::Sub | BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor => {
                    let dop = match op {
                        BinOp::Add => Dp::Add,
                        BinOp::Sub => Dp::Sub,
                        BinOp::BitAnd => Dp::And,
                        BinOp::BitOr => Dp::Orr,
                        _ => Dp::Eor,
                    };
                    let v = self.load2(a, b, &|v| enc::dp_imm_ok(dop, ANY, v))?;
                    self.a.dp(dop, ANY, R0, R0, Self::op2(v));
                }
                BinOp::Mul => {
                    self.load2(a, b, &|_| false)?;
                    self.a.mul(ANY, R0, R0, R2);
                }
                BinOp::Div | BinOp::Rem => {
                    self.load2(a, b, &|_| false)?;
                    if op == BinOp::Div {
                        self.a.div(s, R0, R0, R2);
                    } else {
                        self.a.div(s, R1, R0, R2);
                        self.a.mls(R0, R1, R2, R0);
                    }
                }
                BinOp::Shl | BinOp::Shr => {
                    self.load_op(a, R0, R1)?;
                    self.load_op(b, R2, R3)?;
                    self.a.dp(Dp::And, ANY, R2, R2, Op2::Imm(bits - 1));
                    let k = match (op, s) {
                        (BinOp::Shl, _) => ShiftKind::Lsl,
                        (_, true) => ShiftKind::Asr,
                        _ => ShiftKind::Lsr,
                    };
                    self.a.shift_reg(k, ANY, R0, R0, R2);
                }
                _ => unreachable!(),
            }
            return Ok(());
        }
        // 64-bit
        match op {
            BinOp::Add | BinOp::Sub => {
                self.load_op(a, R0, R1)?;
                self.load_op(b, R2, R3)?;
                let (lo, hi) = if op == BinOp::Add { (Dp::Add, Dp::Adc) } else { (Dp::Sub, Dp::Sbc) };
                self.a.dp(lo, Flags::Set, R0, R0, Op2::r(R2));
                self.a.dp(hi, ANY, R1, R1, Op2::r(R3));
            }
            BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor => {
                self.load_op(a, R0, R1)?;
                self.load_op(b, R2, R3)?;
                let d = match op {
                    BinOp::BitAnd => Dp::And,
                    BinOp::BitOr => Dp::Orr,
                    _ => Dp::Eor,
                };
                self.a.dp(d, ANY, R0, R0, Op2::r(R2));
                self.a.dp(d, ANY, R1, R1, Op2::r(R3));
            }
            BinOp::Mul => {
                self.load_op(a, R0, R1)?;
                self.load_op(b, R2, R3)?;
                self.mul64();
            }
            BinOp::Div | BinOp::Rem => {
                self.load_op(a, R0, R1)?;
                self.load_op(b, R2, R3)?;
                self.call_ext(if s { "__aeabi_ldivmod" } else { "__aeabi_uldivmod" });
                if op == BinOp::Rem {
                    self.a.mov(ANY, R0, Op2::r(R2));
                    self.a.mov(ANY, R1, Op2::r(R3));
                }
            }
            BinOp::Shl | BinOp::Shr => {
                self.load_op(a, R0, R1)?;
                self.load_op(b, R2, R3)?;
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
            Ovf::Flag => self.set_cond(c, R4),
        }
    }

    /// r0(:r1) = a op b, with the overflow reported through `ovf`.
    fn checked(&mut self, op: BinOp, a: &Operand, b: &Operand, ovf: Ovf) -> R<()> {
        let t = self.op_ty(a)?;
        let l = self.l(t);
        let s = l.signed();
        let size = l.size;
        match op {
            BinOp::Add | BinOp::Sub | BinOp::Mul if size <= 4 => {
                let dop = match op {
                    BinOp::Add => Dp::Add,
                    BinOp::Sub => Dp::Sub,
                    _ => Dp::Add,
                };
                let wide = size == 4;
                let f = if wide { Flags::Set } else { ANY };
                let v = if op == BinOp::Mul {
                    self.load2(a, b, &|_| false)?
                } else {
                    self.load2(a, b, &|v| enc::dp_imm_ok(dop, f, v))?
                };
                if op == BinOp::Mul {
                    if wide {
                        if s {
                            self.a.mull(Mull::Smull, R0, R1, R0, R2);
                            self.a.cmp(R1, Op2::Reg(R0, Shift { kind: ShiftKind::Asr, amt: 31 }));
                        } else {
                            self.a.mull(Mull::Umull, R0, R1, R0, R2);
                            self.a.cmp(R1, Op2::Imm(0));
                        }
                        self.ovf_at(Cond::Ne, ovf);
                        return Ok(());
                    }
                    self.a.mul(ANY, R0, R0, R2);
                } else {
                    self.a.dp(dop, f, R0, R0, Self::op2(v));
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
                    self.a.ext(if size == 1 { Ext::Sxtb } else { Ext::Sxth }, R1, R0, 0);
                    self.a.cmp(R1, Op2::r(R0));
                } else {
                    self.a.shift(ShiftKind::Lsr, Flags::Set, R1, R0, (size * 8) as u8);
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
                self.load_op(a, R0, R1)?;
                self.load_op(b, R2, R3)?;
                if size <= 4 {
                    self.a.shift_reg(k, ANY, R0, R0, R2);
                }
                if b64 {
                    self.a.cmp(R3, Op2::Imm(0));
                    self.a.it(Cond::Eq, &[]);
                }
                self.a.cmp(R2, Op2::Imm(bits));
                self.ovf_at(Cond::Hs, ovf);
                if size > 4 {
                    self.a.dp(Dp::And, ANY, R2, R2, Op2::Imm(63));
                    self.call_ext(match k {
                        ShiftKind::Lsl => "__aeabi_llsl",
                        ShiftKind::Asr => "__aeabi_lasr",
                        _ => "__aeabi_llsr",
                    });
                }
            }
            _ => return Err(err("CheckedBinOp of an operation that isn't checked")),
        }
        Ok(())
    }

    fn unop(&mut self, op: UnOp, a: &Operand) -> R<()> {
        let t = self.op_ty(a)?;
        let l = self.l(t);
        self.load_op(a, R0, R1)?;
        let wide = l.size > 4;
        match op {
            UnOp::Not => {
                if matches!(self.cx.tcx.kind(t), TyKind::Bool) {
                    self.a.dp(Dp::Eor, ANY, R0, R0, Op2::Imm(1));
                } else {
                    self.a.mvn(ANY, R0, Op2::r(R0));
                    if wide {
                        self.a.mvn(ANY, R1, Op2::r(R1));
                    }
                }
            }
            UnOp::Neg => {
                if l.float.is_some() {
                    let r = if wide { R1 } else { R0 };
                    self.a.dp(Dp::Eor, ANY, r, r, Op2::Imm(0x8000_0000));
                } else if wide {
                    self.a.dp(Dp::Rsb, Flags::Set, R0, R0, Op2::Imm(0));
                    self.a.mov(Flags::Keep, R12, Op2::Imm(0));
                    self.a.dp(Dp::Sbc, ANY, R1, R12, Op2::r(R1));
                } else {
                    self.a.dp(Dp::Rsb, ANY, R0, R0, Op2::Imm(0));
                }
            }
        }
        Ok(())
    }

    /// r0(:r1) = a as `to`.
    fn cast(&mut self, k: CastKind, a: &Operand, to: TyId) -> R<()> {
        let ft = self.op_ty(a)?;
        let fl = self.l(ft);
        let tl = self.l(to);
        match k {
            CastKind::IntToInt => {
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
                    let p = pointee(self.cx, ft)?;
                    let n = match self.cx.tcx.kind(p) {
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
        Ok(())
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

    fn goto(&mut self, b: Bb) -> R<()> {
        let l = *self.blocks.get(b.0 as usize).ok_or_else(|| err("block out of range"))?;
        self.a.b(l);
        Ok(())
    }

    fn block(&mut self, i: usize) -> R<()> {
        let body = self.body;
        let blk = &body.blocks[i];
        if let (Some((last, init)), TermKind::Assert { cond: Operand::Copy(cp) | Operand::Move(cp), expected, msg, target }) =
            (blk.stmts.split_last(), &blk.term.kind)
        {
            if let StmtKind::Assign(p, rv) = &last.kind {
                let copy = matches!(blk.term.kind, TermKind::Assert { cond: Operand::Copy(_), .. });
                for s in init {
                    self.stmt(s)?;
                }
                if self.fused_assert(p, rv, cp, *expected, msg, blk.term.span, copy)? {
                    return self.goto(*target);
                }
                self.stmt(last)?;
                return self.term(&blk.term);
            }
        }
        for s in &blk.stmts {
            self.stmt(s)?;
        }
        self.term(&blk.term)
    }

    /// Lower `p = rv; assert(cp == expected)` as one compare-and-branch
    /// when it has that shape: true if it did.
    #[allow(clippy::too_many_arguments)]
    fn fused_assert(&mut self, p: &Place, rv: &Rvalue, cp: &Place, expected: bool, msg: &AssertKind, span: Sp, copy: bool) -> R<bool> {
        match rv {
            Rvalue::CheckedBinOp(op, a, b) if !expected => {
                let mut flag = p.clone();
                flag.proj.push(Proj::Field(1));
                if *cp != flag {
                    return Ok(false);
                }
                let Some(k) = Self::assert_kind(msg) else { return Ok(false) };
                let loc = self.loc_of(span);
                let cold = self.cold_label(ColdKind::Overflow(k), loc);
                self.checked(*op, a, b, Ovf::Branch(cold))?;
                let dt = self.place_ty(p)?;
                if copy {
                    self.a.mov(ANY, R4, Op2::Imm(0));
                }
                self.store_checked(p, dt, copy)?;
                Ok(true)
            }
            Rvalue::BinOp(op @ (BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge), a, b) => {
                if cp != p {
                    return Ok(false);
                }
                let t = self.op_ty(a)?;
                let l = self.l(t);
                if l.float.is_some() || !l.in_regs() || l.class == Class::Pair {
                    return Ok(false);
                }
                let loc = self.loc_of(span);
                if let AssertKind::Bounds { len, index } = msg {
                    // index < len, expected true: cmp index, len; bhs cold
                    if *op == BinOp::Lt && expected && same(a, index) && same(b, len) && l.size <= 4 {
                        self.load_op(a, R0, R2)?;
                        self.load_op(b, R1, R3)?;
                        let cold = self.cold_label(ColdKind::Bounds, loc);
                        self.a.cmp(R0, Op2::r(R1));
                        self.a.bcond(Cond::Hs, cold);
                        if copy {
                            self.a.mov(ANY, R0, Op2::Imm(1));
                            self.store_place(p, R0, R1)?;
                        }
                        return Ok(true);
                    }
                    return Ok(false);
                }
                let Some(k) = Self::assert_kind(msg) else { return Ok(false) };
                let cold = self.cold_label(ColdKind::Overflow(k), loc);
                // x == 0 / x != 0 on a 32-bit value: cbz/cbnz
                if l.size <= 4 && matches!(op, BinOp::Eq | BinOp::Ne) && self.imm_of(b)? == Some(0) {
                    self.load_op(a, R0, R1)?;
                    // fails when (x == 0) != expected
                    let fail_on_zero = (*op == BinOp::Eq) != expected;
                    self.a.cbz(!fail_on_zero, R0, cold);
                } else {
                    let Some(c) = self.compare(*op, a, b)? else { return Ok(false) };
                    self.a.bcond(if expected { c.invert() } else { c }, cold);
                }
                if copy {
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
                self.load_op(cond, R0, R1)?;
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
                self.a.cbz(!*expected, R0, cold);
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
        self.load_op(discr, R0, R1)?;
        let other = *self.blocks.get(otherwise.0 as usize).ok_or_else(|| err("block out of range"))?;
        let mut labs = Vec::new();
        for &(_, b) in targets {
            labs.push(*self.blocks.get(b.0 as usize).ok_or_else(|| err("block out of range"))?);
        }
        if l.size > 4 {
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
            if lo != 0 {
                self.add_imm(R0, R0, (-lo) as i32);
            }
            if enc::test_imm_ok(Test::Cmp, span) {
                self.a.cmp(R0, Op2::Imm(span));
            } else {
                self.a.mov32(ANY, R12, span);
                self.a.cmp(R0, Op2::r(R12));
            }
            self.a.bcond(Cond::Hs, other);
            self.a.table(R0, &tab);
            return Ok(());
        }
        for (i, &v) in vals.iter().enumerate() {
            let v = v as u32;
            if v == 0 {
                self.a.cbz(false, R0, labs[i]);
                continue;
            }
            if enc::test_imm_ok(Test::Cmp, v) {
                self.a.cmp(R0, Op2::Imm(v));
            } else {
                self.a.mov32(ANY, R12, v);
                self.a.cmp(R0, Op2::r(R12));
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
        for (i, op) in args.iter().enumerate() {
            let locs = &abi.args[i];
            if locs.is_empty() {
                continue;
            }
            let t = self.op_ty(op)?;
            let l = self.l(t);
            // registers or r6 for each word, stack words stored from r6
            let dst = |w: usize| match locs[w] {
                WLoc::Reg(r) => reg(r),
                WLoc::Stack(_) => R6,
            };
            let all_regs = locs.iter().all(|w| matches!(w, WLoc::Reg(_)));
            if all_regs && (l.in_regs() || matches!(op, Operand::Const(_))) {
                self.load_op(op, dst(0), if locs.len() > 1 { dst(1) } else { R7 })?;
                continue;
            }
            match op {
                Operand::Const(_) => {
                    // a register value split onto the stack (a fat pointer at r3)
                    self.load_op(op, R6, R7)?;
                    for (w, loc) in locs.iter().enumerate() {
                        let r = if w == 0 { R6 } else { R7 };
                        match *loc {
                            WLoc::Reg(x) => {
                                self.a.mov(ANY, reg(x), Op2::r(r));
                            }
                            WLoc::Stack(o) => self.st(Mem::W, r, SP, o as i32),
                        }
                    }
                }
                Operand::Copy(p) | Operand::Move(p) => {
                    let (b, o, _) = self.addr_of(p, R5)?;
                    for (w, loc) in locs.iter().enumerate() {
                        let r = dst(w);
                        if l.in_regs() && l.class != Class::Pair && l.size <= 4 {
                            self.load_scalar(l, b, o, r, R7);
                        } else {
                            self.load_word(b, o, l.size, l.align, w as u32, r);
                        }
                        if let WLoc::Stack(so) = *loc {
                            self.st(Mem::W, R6, SP, so as i32);
                        }
                    }
                }
            }
        }
        if abi.ret == Ret::Indirect {
            let (b, o, _) = self.addr_of(dest, R5)?;
            self.add_imm(R0, b, o);
        }
        match func {
            Callee::Fn(f) => {
                let s = self.fn_sym(*f)?;
                self.a.bl(s);
            }
            Callee::Ptr(op) => {
                self.load_op(op, R12, R7)?;
                self.a.blx(R12);
            }
        }
        if let Ret::Regs(_) = abi.ret {
            self.store_place(dest, R0, R1)?;
        }
        Ok(())
    }

    // ------------------------------------------------------------------
    // the function

    fn prologue(&mut self) -> R<()> {
        self.frame.prologue(&mut self.a);
        let body = self.body;
        let params: Vec<TyId> = (1..=body.arg_count).map(|i| body.locals[i as usize].ty).collect();
        let ret_ty = body.locals[0].ty;
        let abi = self.cx.abi(&params, ret_ty, false);
        if self.ret_indirect {
            self.st(Mem::W, R0, SP, self.slots[0]);
        }
        for (i, locs) in abi.args.iter().enumerate() {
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

/// Lower one body to code.
fn lower_body(cx: &mut Cx, body: &Body) -> R<crate::codegen::thumb::asm::Code> {
    let ret_ty = body.locals.first().ok_or_else(|| err("a body without a return place"))?.ty;
    let params: Vec<TyId> = (1..=body.arg_count).map(|i| body.locals[i as usize].ty).collect();
    let abi = cx.abi(&params, ret_ty, false);
    let ret_indirect = abi.ret == Ret::Indirect;
    // outgoing stack arguments: the largest call's
    let mut out = 0;
    for b in &body.blocks {
        if let TermKind::Call { func, .. } = &b.term.kind {
            let (ps, r, ext, _) = cx.sig(body, func)?;
            out = out.max(cx.abi(&ps, r, ext).stack);
        }
    }
    let mut off = (out + 7) & !7;
    let mut slots = Vec::with_capacity(body.locals.len());
    for (i, d) in body.locals.iter().enumerate() {
        let l = cx.l(d.ty);
        if i == 0 && ret_indirect {
            slots.push(off as i32);
            off += 4;
            continue;
        }
        if l.zst() || l.class == Class::Unsized {
            slots.push(0);
            continue;
        }
        let al = l.align.max(4);
        off = (off + al - 1) & !(al - 1);
        slots.push(off as i32);
        off += (l.size + 3) & !3;
    }
    let frame = Frame::new(SAVED, off - out, out, true);
    let mut a = Asm::new();
    let blocks: Vec<Label> = (0..body.blocks.len()).map(|_| a.label()).collect();
    let ret_label = a.label();
    let mut fx = Fx { cx, body, a, blocks, ret_label, slots, ret_indirect, ret: abi.ret, frame, cold: Vec::new() };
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

/// What [`compile`] reports about the object.
#[derive(Clone, Copy, Debug, Default)]
pub struct Stats {
    pub text: u32,
    pub functions: u32,
}

/// Compile the crate: one object with every body. `srcs[i]` is the text
/// of `FileId(i)`, for panic columns in chars (empty: columns in bytes).
/// Every `FnKind::Local` function must have a body.
pub fn compile(tcx: &mut Tcx, bodies: &[Body], srcs: &[&[u8]]) -> Result<(Vec<u8>, Stats), String> {
    let mut obj = Obj::in_memory();
    let mut ext: Vec<(String, Sym)> = Vec::new();
    let mut fns = Vec::new();
    for (i, f) in tcx.fns.iter().enumerate() {
        let s = match f.kind {
            FnKind::Extern => {
                if let Some(&(_, s)) = ext.iter().find(|(n, _)| *n == f.symbol) {
                    s
                } else {
                    let s = obj.declare(f.symbol.as_bytes(), Bind::Global);
                    ext.push((f.symbol.clone(), s));
                    s
                }
            }
            FnKind::Local => {
                let global = tcx.lang.entry == Some(FnId(i as u32));
                obj.declare(f.symbol.as_bytes(), if global { Bind::Global } else { Bind::Local })
            }
        };
        fns.push(s);
    }
    let mut cx = Cx { tcx, lay: Layouts::new(), obj, srcs, fns, data: Vec::new(), ext, files: Vec::new(), locs: Vec::new() };
    let ndata = cx.tcx.data.len();
    for i in 0..ndata {
        let d = cx.tcx.data[i].clone();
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
    let mut defined = alloc::vec![false; cx.fns.len()];
    let mut stats = Stats::default();
    for b in bodies {
        let i = b.func.0 as usize;
        if i >= cx.fns.len() || cx.tcx.fns[i].kind != FnKind::Local {
            return Err(err("a body for a function that is not local"));
        }
        if defined[i] {
            return Err(err("two bodies for one function"));
        }
        let code = lower_body(&mut cx, b).map_err(|mut e| {
            e.push_str(" (in ");
            e.push_str(&cx.tcx.fns[i].symbol);
            e.push(')');
            e
        })?;
        let sym = cx.fns[i];
        cx.obj.define_fn(sym, code, 2);
        defined[i] = true;
        stats.functions += 1;
    }
    for (i, f) in cx.tcx.fns.iter().enumerate() {
        if f.kind == FnKind::Local && !defined[i] {
            let mut e = err("no body for ");
            e.push_str(&f.symbol);
            return Err(e);
        }
    }
    mulo_helpers(&mut cx);
    stats.text = cx.obj.text_len();
    Ok((cx.obj.to_vec(), stats))
}
