//! IR to Thumb-2: lowering v0 (plan 3.3, 3.4). Owner: workstream F.
//!
//! [`Session`] (and [`compile`]) turn the crate's IR bodies into one
//! relocatable object. Each body goes through the LIR ([`isel`],
//! [`lir`]: virtual registers and a linear-scan allocator), or with
//! `-Z regalloc=off` through lowering v0 below, the reference path (and
//! the fallback for anything the LIR declines). v0 is the `v0` feature,
//! host only: the board build leaves it out (Cargo.toml).
//!
//! # Lowering v0
//!
//! Every local lives in a frame slot. Each statement loads what it
//! reads into registers, computes, and stores. Scratch, inside one
//! statement:
//!
//! | | |
//! |---|---|
//! | r0-r3 | operand values; call arguments and results |
//! | r0 | a source's address (the register being loaded); memory copies |
//! | r2 | a destination's address; r3 the overflow flag of an unfused `CheckedBinOp` |
//! | r12, lr | index and constant scratch while computing an address |
//!
//! A function pushes lr. Slots are `sp`-relative above the outgoing
//! argument area (and a scratch area for unaligned aggregate arguments), 4-aligned (8 for
//! 8-aligned types) and word-rounded, so a whole local can be moved as
//! words; a place inside one is accessed with its own size and
//! alignment. Values loaded into registers are normalized (narrow signed
//! integers sign-extended, unsigned ones zero-extended), so 32-bit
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
use crate::codegen::layout::{Class, Layouts, NicheEnc};
use crate::codegen::regalloc::{stmt_events, successors, term_events, Ev};
#[cfg(all(feature = "v0", not(feature = "board")))]
use crate::codegen::thumb::asm::{Asm, Label};
#[cfg(all(feature = "v0", not(feature = "board")))]
use crate::codegen::thumb::enc::{self, Addr, Dp, Ext, Mem, Mull, Test};
#[cfg(all(feature = "v0", not(feature = "board")))]
use crate::codegen::thumb::frame::Frame;
#[cfg(all(feature = "v0", not(feature = "board")))]
use crate::codegen::thumb::{Cond, Flags, Op2, Reg};
#[cfg(all(feature = "v0", not(feature = "board")))]
use crate::codegen::thumb::{Shift, ShiftKind};
use crate::codegen::Sym;
use crate::diag::FileId;
use crate::ir::*;
#[cfg(all(feature = "v0", not(feature = "board")))]
use crate::syntax::ast::Sp;
use crate::ty::{DataDef, DataId, DataVal, FloatTy, FnId, FnKind, IntTy, TyId, TyKind, Tcx};

mod facts;
mod isel;
mod lir;

type R<T> = Result<T, String>;

// lowering v0's registers
#[cfg(all(feature = "v0", not(feature = "board")))]
const R0: Reg = Reg::R0;
#[cfg(all(feature = "v0", not(feature = "board")))]
const R1: Reg = Reg::R1;
#[cfg(all(feature = "v0", not(feature = "board")))]
const R2: Reg = Reg::R2;
#[cfg(all(feature = "v0", not(feature = "board")))]
const R3: Reg = Reg::R3;
#[cfg(all(feature = "v0", not(feature = "board")))]
const R12: Reg = Reg::R12;
#[cfg(all(feature = "v0", not(feature = "board")))]
const LR: Reg = Reg::LR;
#[cfg(all(feature = "v0", not(feature = "board")))]
const SP: Reg = Reg::SP;
#[cfg(all(feature = "v0", not(feature = "board")))]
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

#[cold]
#[inline(never)]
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
    /// external symbols by name (runtime, libgcc, libc), sorted by name
    /// (sorted Vecs rather than BTreeMaps: less of the board's text)
    ext: Vec<(String, Sym)>,
    files: Vec<Option<Sym>>,
    /// `rs_loc` records by (file, line, col), sorted
    locs: Vec<((u32, u32, u32), Sym)>,
    /// the LIR allocator's working memory, reused from body to body
    scratch: lir::Scratch,
    /// the arrays of constants in .rodata ([`Cx::blob`]), by their bytes
    blobs: Vec<(Vec<u8>, Sym)>,
}

/// A fn whose symbol is not in the object (yet): it goes in when a body
/// refers to the fn or defines it, so a fn nothing uses (most of
/// std-lite's, in a given program) leaves no undefined symbol behind.
const UNDECL: Sym = Sym(u32::MAX);

impl<'t> Cx<'t> {
    /// The symbol of data item `d`, defined on first use (F0): an object
    /// holds only the data its code reaches (not std's whole table: its
    /// Unicode tables are in libstd.a's members, which use them).
    fn data_sym(&mut self, d: DataId) -> R<Sym> {
        match self.data.get(d.0 as usize).copied() {
            Some(UNDECL) => self.define_data(d.0 as usize),
            Some(s) => Ok(s),
            None => Err(err("data id out of range")),
        }
    }

    #[inline(never)]
    fn define_data(&mut self, i: usize) -> R<Sym> {
        let s = match self.tcx.data[i].clone() {
            DataDef::Bytes(b) => {
                let s = self.obj.declare(b"", Bind::Local);
                self.obj.define_data(s, Sec::Rodata, &b, 1);
                s
            }
            DataDef::Vtable { ty, methods } => self.vtable(ty, &methods)?,
            DataDef::Loc { file, line, col } => self.loc(file, line, col),
            DataDef::Spec { fill, width, precision, flags, align, ty } => {
                let s = self.obj.declare(b"", Bind::Local);
                let mut rec = [0u8; 16];
                rec[0..4].copy_from_slice(&fill.to_le_bytes());
                rec[4..8].copy_from_slice(&width.to_le_bytes());
                rec[8..12].copy_from_slice(&precision.to_le_bytes());
                rec[12] = flags;
                rec[13] = align;
                rec[14] = ty;
                self.obj.define_data(s, Sec::Rodata, &rec, 4);
                s
            }
            DataDef::Extern(name) => self.ext(&name),
            // G257: std's is its symbol in libstd.a: one copy, and the one
            // its `.init_array` initializes
            DataDef::Static { .. } if i < self.tcx.data.lib_len() => self.ext(&static_name(i)),
            DataDef::Static { ty, val } => {
                // the symbol first: a value may refer back to it (a
                // library's are global: a program refers to them, above)
                #[cfg(not(feature = "board"))]
                let s = match self.obj.keep_calls {
                    true => self.obj.declare(static_name(i).as_bytes(), Bind::Global),
                    false => self.obj.declare(b"", Bind::Local),
                };
                #[cfg(feature = "board")]
                let s = self.obj.declare(b"", Bind::Local);
                self.data[i] = s;
                let l = self.lay.of(self.tcx, ty);
                let (size, align) = (l.size, l.align);
                let mut buf = alloc::vec![0u8; size as usize];
                let mut rels = Vec::new();
                self.static_val(ty, &val, 0, &mut buf, &mut rels)?;
                // G169: a `static mut`'s is writable
                let sec = if self.tcx.mut_data.contains(&DataId(i as u32)) { Sec::Data } else { Sec::Rodata };
                let off = self.obj.define_data(s, sec, &buf, align.max(1));
                for (o, d) in rels {
                    let t = self.data_sym(d)?;
                    self.obj.reloc(sec, off + o, t);
                }
                // G257: its run-time initializer's `.init_array` entry, in
                // its archive member: a word after it refers to the entry
                #[cfg(not(feature = "board"))]
                if let Some(&(_, f)) = self.tcx.static_inits.iter().find(|x| x.0 .0 as usize == i) {
                    let e = self.obj.declare(b"", Bind::Local);
                    self.obj.put_ptr(sec, e, 0);
                    let f = self.fn_sym(f)?;
                    self.obj.define_init(e, f);
                }
                s
            }
        };
        self.data[i] = s;
        Ok(s)
    }

    /// The symbol of a fn, declared on first use; a generic one has none
    /// (only its instances have code).
    fn fn_sym(&mut self, f: FnId) -> R<Sym> {
        match self.fns.get(f.0 as usize).copied() {
            Some(UNDECL) => self.declare_fn(f.0 as usize),
            Some(s) => Ok(s),
            None => Err(err("fn id out of range")),
        }
    }

    #[inline(never)]
    fn declare_fn(&mut self, i: usize) -> R<Sym> {
        let f = &self.tcx.fns[i];
        let s = match f.kind {
            // defined in another object: an undefined global
            FnKind::Extern | FnKind::Foreign => {
                let name = f.symbol.clone();
                if f.kind == FnKind::Foreign {
                    // the first Foreign fn refers to the library's build
                    // id too (CgOpts::lib): a word in .rodata
                    let n = self.ext.len();
                    let id = self.ext(crate::meta::STD_ID_SYMBOL);
                    if self.ext.len() > n {
                        self.obj.put_ptr(Sec::Rodata, id, 0);
                    }
                }
                self.ext(&name)
            }
            FnKind::Local if f.generics > 0 => return Err(err("a generic fn reached codegen")),
            FnKind::Local => {
                let global = self.tcx.lang.entry == Some(FnId(i as u32));
                self.obj.declare(f.symbol.as_bytes(), if global { Bind::Global } else { Bind::Local })
            }
        };
        self.fns[i] = s;
        Ok(s)
    }

    fn l(&mut self, t: TyId) -> L {
        let l = self.lay.of(self.tcx, t);
        L { size: l.size, align: l.align, class: l.class, float: l.float, tag: l.tag, elem: l.elem }
    }

    /// Is `t` a `Box<dyn Trait>`? Its drop is rs_box_dyn_drop (contract
    /// 3.4.7), not glue.
    fn box_dyn(&self, t: TyId) -> bool {
        matches!(self.tcx.kind(t), TyKind::Adt(a, xs) if Some(*a) == self.tcx.lang.boxed && xs.first().is_some_and(|&x| matches!(self.tcx.kind(x), TyKind::Dyn(..))))
    }

    fn ext(&mut self, name: &str) -> Sym {
        match self.ext.binary_search_by(|e| e.0.as_str().cmp(name)) {
            Ok(i) => self.ext[i].1,
            Err(i) => {
                let s = self.obj.declare(name.as_bytes(), Bind::Global);
                self.ext.insert(i, (String::from(name), s));
                s
            }
        }
    }

    /// The vtable of `ty` for a trait whose methods are `methods` (plan
    /// 3.4), in .rodata: the words `{drop, size, align, methods..}`. drop
    /// is `ty`'s glue (`fn(&mut T)`), 0 when it has none; each method is
    /// its fn's address, 0 for None (a method a vtable can't call: `where
    /// Self: Sized`). Addresses are ABS32 relocations, which keep a
    /// function's Thumb bit. One per `DataDef::Vtable`: sema and mono make one per
    /// (type, dyn type), local to each object (contract 3.4.5).
    fn vtable(&mut self, ty: TyId, methods: &[Option<FnId>]) -> R<Sym> {
        let l = self.l(ty);
        if l.class == Class::Unsized {
            return Err(err("a vtable of an unsized type"));
        }
        let mut slots = alloc::vec![self.tcx.drop_glue_of(ty), None, None];
        slots.extend_from_slice(methods);
        let mut words = alloc::vec![0u8; 4 * slots.len()];
        words[4..8].copy_from_slice(&l.size.to_le_bytes());
        words[8..12].copy_from_slice(&l.align.to_le_bytes());
        let s = self.obj.declare(b"", Bind::Local);
        let off = self.obj.define_data(s, Sec::Rodata, &words, 4);
        for (w, f) in slots.into_iter().enumerate() {
            if let Some(f) = f {
                let fs = self.fn_sym(f)?;
                self.obj.reloc(Sec::Rodata, off + 4 * w as u32, fs);
            }
        }
        Ok(s)
    }

    /// A local .rodata object holding `bytes` (word-aligned), one per
    /// distinct contents in the object: an array of constants, copied in
    /// where it is used (the LIR's `const_agg`; v0 stores each element).
    fn blob(&mut self, bytes: &[u8]) -> Sym {
        if let Some((_, s)) = self.blobs.iter().find(|(b, _)| b == bytes) {
            return *s;
        }
        let s = self.obj.declare(b"", Bind::Local);
        self.obj.define_data(s, Sec::Rodata, bytes, 4);
        self.blobs.push((bytes.to_vec(), s));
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
        let at = match self.locs.binary_search_by(|e| e.0.cmp(&key)) {
            Ok(i) => return self.locs[i].1,
            Err(i) => i,
        };
        let fs = self.file_sym(f);
        let len = self.tcx.files.get(f.0 as usize).map_or(0, |f| f.name.len() as u32);
        let s = self.obj.declare(b"", Bind::Local);
        let mut rec = [0u8; 16];
        rec[4..8].copy_from_slice(&len.to_le_bytes());
        rec[8..12].copy_from_slice(&line.to_le_bytes());
        rec[12..16].copy_from_slice(&col.to_le_bytes());
        let off = self.obj.define_data(s, Sec::Rodata, &rec, 4);
        self.obj.reloc(Sec::Rodata, off, fs);
        self.locs.insert(at, (key, s));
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
        let (line, start) = sf.line_of(at);
        (line + 1, at - start + 1)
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
                    _ => Err(err("call through a non-fn-pointer")),
                }
            }
            Callee::Generic(..) | Callee::Trait(..) => Err(err("a generic call reached codegen")),
            Callee::Virtual(..) => Err(err("a virtual call has no signature")),
        }
    }

    /// The (params, ret, extern) of a call: a virtual one's are its
    /// operands' and its destination's (contract 3.4.6), the receiver as
    /// its data word, a thin pointer.
    #[cfg(all(feature = "v0", not(feature = "board")))]
    fn call_sig(&mut self, body: &Body, c: &Callee, args: &[Operand], dest: &Place) -> R<(Vec<TyId>, TyId, bool)> {
        if !matches!(c, Callee::Virtual(..)) {
            let (p, r, e, _) = self.sig(body, c)?;
            return Ok((p, r, e));
        }
        let mut ps = args.iter().map(|a| op_ty(self, body, a)).collect::<R<Vec<_>>>()?;
        let u8t = self.tcx.intern(TyKind::Int(IntTy::U8));
        *ps.first_mut().ok_or_else(|| err("a virtual call without a receiver"))? = self.tcx.intern(TyKind::RawPtr(crate::ty::Mutbl::Not, u8t));
        Ok((ps, place_ty(self, body, dest)?, false))
    }

    /// The type of field `n` of `t` (of variant `v` for an enum).
    fn field_ty(&mut self, t: TyId, v: Option<u32>, n: u32) -> R<TyId> {
        match self.tcx.kind(t).clone() {
            TyKind::Tuple(ts) => ts.get(n as usize).copied().ok_or_else(|| err("tuple field out of range")),
            // a closure's environment: the tuple of its upvars
            TyKind::Closure(c, args) => {
                let u = self.tcx.closures.get(c.0 as usize).and_then(|d| d.upvars.get(n as usize)).map(|u| u.ty);
                let u = u.ok_or_else(|| err("upvar out of range"))?;
                Ok(self.tcx.subst(u, &args))
            }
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

    /// A static's value of type `t` into `buf` at `off`, laid out as an
    /// aggregate store lays it out (padding stays zero); `rels`: the
    /// offsets of the words that are another data item's address.
    fn static_val(&mut self, t: TyId, v: &DataVal, off: u32, buf: &mut [u8], rels: &mut Vec<(u32, DataId)>) -> R<()> {
        let bad = || err("static value doesn't fit its type");
        let l = self.lay.of(self.tcx, t);
        let (size, fat) = (l.size, l.class == Class::Pair);
        let put = |buf: &mut [u8], at: u32, n: u32, bits: u64| -> R<()> {
            let dst = buf.get_mut(at as usize..(at + n) as usize).ok_or_else(bad)?;
            dst.copy_from_slice(&bits.to_le_bytes()[..n as usize]);
            Ok(())
        };
        match v {
            DataVal::Zst => Ok(()),
            DataVal::Int(b) | DataVal::Float(b) if size <= 8 && !fat => put(buf, off, size, *b),
            DataVal::Ref(d) if size == 4 => {
                rels.push((off, *d));
                Ok(())
            }
            DataVal::Str(d) if fat => {
                let n = match self.tcx.data.get(d.0 as usize) {
                    Some(DataDef::Bytes(b)) => b.len() as u64,
                    _ => return Err(err("static &str: data not bytes")),
                };
                rels.push((off, *d));
                put(buf, off + 4, 4, n)
            }
            // a fat pointer: [data, len]
            DataVal::Agg(vs) if fat => match &vs[..] {
                [DataVal::Ref(d), DataVal::Int(n)] => {
                    rels.push((off, *d));
                    put(buf, off + 4, 4, *n)
                }
                _ => Err(bad()),
            },
            DataVal::Agg(vs) => {
                if let TyKind::Array(e, n) = *self.tcx.kind(t) {
                    if vs.len() != n as usize {
                        return Err(bad());
                    }
                    let es = self.lay.of(self.tcx, e).size;
                    for (i, x) in vs.iter().enumerate() {
                        self.static_val(e, x, off + es * i as u32, buf, rels)?;
                    }
                    return Ok(());
                }
                if self.nfields(t, 0) != Some(vs.len()) {
                    return Err(bad());
                }
                for (i, x) in vs.iter().enumerate() {
                    let ft = self.field_ty(t, None, i as u32)?;
                    let fo = self.field_off(t, None, i as u32)?;
                    self.static_val(ft, x, off + fo, buf, rels)?;
                }
                Ok(())
            }
            DataVal::Variant(k, vs) => {
                if !matches!(self.tcx.kind(t), TyKind::Adt(..)) || self.nfields(t, *k) != Some(vs.len()) {
                    return Err(bad());
                }
                if let Some((at, n, x)) = self.tag_write(t, *k)? {
                    put(buf, off + at, n, x as u64)?;
                }
                for (i, x) in vs.iter().enumerate() {
                    let ft = self.field_ty(t, Some(*k), i as u32)?;
                    let fo = self.field_off(t, Some(*k), i as u32)?;
                    self.static_val(ft, x, off + fo, buf, rels)?;
                }
                Ok(())
            }
            _ => Err(bad()),
        }
    }

    /// The fields of a tuple, or of variant `v` of an ADT.
    fn nfields(&self, t: TyId, v: u32) -> Option<usize> {
        match self.tcx.kind(t) {
            TyKind::Tuple(ts) => Some(ts.len()),
            TyKind::Adt(a, _) => self.tcx.adt(*a).variants.get(v as usize).map(|vd| vd.fields.len()),
            _ => None,
        }
    }

    /// `size_of::<t>()`, `align_of::<t>()` or `is_copy::<t>()` (a bool).
    fn null_op(&mut self, op: NullOp, t: TyId) -> R<u32> {
        let l = self.lay.of(self.tcx, t);
        Ok(match op {
            NullOp::IsCopy => self.tcx.is_copy(t) as u32,
            NullOp::NeedsDrop => (self.tcx.needs_drop(t) != Some(false)) as u32,
            NullOp::IsSized => (l.class != Class::Unsized) as u32,
            // G237: an unsized T's prefix, alignment and tail element
            _ if l.class == Class::Unsized && l.elem.is_none() => return Err(err("size_of_val or align_of_val of a dyn value")),
            NullOp::ElemSize => l.elem.map_or(0, |e| e.1),
            NullOp::SizeOf => l.size,
            NullOp::AlignOf => l.align,
        })
    }

    fn field_off(&mut self, t: TyId, v: Option<u32>, n: u32) -> R<u32> {
        let l = self.lay.of(self.tcx, t);
        let offs = if !l.variants.is_empty() {
            l.variants.get(v.unwrap_or(0) as usize)
        } else {
            Some(&l.fields)
        };
        offs.and_then(|o| o.get(n as usize)).copied().ok_or_else(|| err("field offset out of range"))
    }

    /// An enum's niche encoding (G57), if it has one.
    pub fn enc(&mut self, t: TyId) -> Option<NicheEnc> {
        self.lay.of(self.tcx, t).enc
    }

    /// What variant `v` of `t` stores to say so: (offset, size, value) of
    /// its tag, or of its niche (G57); None when nothing (no tag, or the
    /// dataful variant).
    #[inline(never)]
    pub fn tag_write(&mut self, t: TyId, v: u32) -> R<Option<(u32, u32, u32)>> {
        let l = self.lay.of(self.tcx, t);
        if let Some(e) = l.enc {
            return Ok(e.val(v).map(|x| (e.at.off, e.at.size as u32, x)));
        }
        let (Some((ts, _)), TyKind::Adt(a, _)) = (l.tag, self.tcx.kind(t)) else { return Ok(None) };
        let d = self.tcx.adt(*a).variants.get(v as usize).ok_or_else(|| err("variant out of range"))?.discr;
        Ok(Some((0, ts as u32, d as u32)))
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
        // a Box is its one field, `ptr: *mut T`, at offset 0: its deref
        // is the pointer's
        TyKind::Adt(a, ts) if Some(*a) == cx.tcx.lang.boxed && ts.len() == 1 => Ok(ts[0]),
        _ => Err(err("deref of a non-pointer")),
    }
}

fn elem_ty(cx: &mut Cx, t: TyId) -> R<TyId> {
    match cx.tcx.kind(t) {
        TyKind::Array(e, _) | TyKind::Slice(e) => Ok(*e),
        TyKind::Str => Ok(cx.tcx.intern(TyKind::Int(IntTy::U8))),
        _ => Err(err("index of a non-array, non-slice")),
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
#[cfg(all(feature = "v0", not(feature = "board")))]
#[derive(Clone, Copy)]
enum Ovf {
    Branch(Label),
    Flag,
}

#[cfg(all(feature = "v0", not(feature = "board")))]
enum ColdKind {
    /// r0 = index, r1 = len already
    Bounds,
    /// load index and len first
    BoundsOps(Operand, Operand),
    Overflow(u32),
}

#[cfg(all(feature = "v0", not(feature = "board")))]
struct Cold {
    label: Label,
    kind: ColdKind,
    loc: Sym,
}

/// One function being lowered.
#[cfg(all(feature = "v0", not(feature = "board")))]
struct Fx<'c, 't> {
    cx: &'c mut Cx<'t>,
    body: &'c Body,
    a: Asm,
    blocks: Vec<Label>,
    ret_label: Label,
    slots: Vec<i32>,
    /// block i's last statement is a CheckedBinOp whose result goes
    /// straight to its final place (the `(T, bool)` temporary elided)
    fwd: Vec<bool>,
    /// how many times each local appears in the body
    uses: Vec<u32>,
    /// locals no code reads or writes (the flags of fused compares and
    /// checks): no slot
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
#[cfg(all(feature = "v0", not(feature = "board")))]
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

#[cfg(all(feature = "v0", not(feature = "board")))]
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
#[cfg(all(feature = "v0", not(feature = "board")))]
fn hi_or(locs: &[WLoc], w: usize) -> Reg {
    match locs.get(w) {
        Some(WLoc::Reg(r)) => reg(*r),
        _ => R12,
    }
}

#[cfg(all(feature = "v0", not(feature = "board")))]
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

    fn local_base(&mut self, l: Local, rd: Reg) -> R<(Reg, i32)> {
        let i = l.0 as usize;
        let off = *self.slots.get(i).ok_or_else(|| err("local out of range"))?;
        if i == 0 && self.ret_indirect {
            self.ld(Mem::W, rd, SP, off);
            return Ok((rd, 0));
        }
        Ok((SP, off))
    }

    /// The address of a place: (base, offset, type). rd (one of r0-r3)
    /// is the scratch, with r12 and lr; the base may be sp.
    fn addr_of(&mut self, p: &Place, rd: Reg) -> R<(Reg, i32, TyId)> {
        let mut t = self.body.locals.get(p.local.0 as usize).ok_or_else(|| err("local out of range"))?.ty;
        // the length of the slice behind the last deref, when a
        // ConstIndex from the end needs it
        let mut fat: Option<Reg> = None;
        let (mut base, mut off) = self.local_base(p.local, rd)?;
        let mut v = None;
        for (k, pr) in p.proj.iter().enumerate() {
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
                            let len = fat.take().ok_or_else(|| err("ConstIndex from end: no slice len"))?;
                            // rd = base + off + (len - offset) * es
                            self.add_imm(rd, base, off);
                            self.add_imm(R12, len, -(offset as i32));
                            if es == 0 {
                            } else if is_pow2(es) {
                                let k = es.trailing_zeros() as u8;
                                self.a.dp(Dp::Add, ANY, rd, rd, Op2::Reg(R12, Shift { kind: ShiftKind::Lsl, amt: k }));
                            } else {
                                if rd == LR {
                                    return Err(err("fn pointer call through an index of a non-power-of-two element"));
                                }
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
                    let (ib, io) = self.local_base(ix, R12)?;
                    self.ld(Mem::W, R12, ib, io);
                    let ir = R12;
                    self.add_imm(rd, base, off);
                    if es == 0 {
                    } else if is_pow2(es) {
                        let k = es.trailing_zeros() as u8;
                        self.a.dp(Dp::Add, ANY, rd, rd, Op2::Reg(ir, Shift { kind: ShiftKind::Lsl, amt: k }));
                    } else {
                        if rd == LR {
                            return Err(err("fn pointer call through an index of a non-power-of-two element"));
                        }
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
            ConstKind::Vtable(..) => return Err(err("a generic constant reached codegen")),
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
                    _ => return Err(err("Str constant: data not bytes")),
                };
                CVal::Addr(self.data_sym(d.0)?, Some(len))
            }
            ConstKind::DataAddr(d) => CVal::Addr(self.data_sym(d.0)?, None),
            ConstKind::FnAddr(f) => CVal::Addr(self.fn_sym(*f)?, None),
            ConstKind::GenericFnAddr(..) => return Err(err("generic fn address in codegen")),
        })
    }

    fn data_sym(&mut self, d: u32) -> R<Sym> {
        self.cx.data_sym(DataId(d))
    }

    fn fn_sym(&mut self, f: FnId) -> R<Sym> {
        self.cx.fn_sym(f)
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
                    return Err(err("aggregate where a scalar was wanted"));
                }
                self.load_scalar(l, b, o, lo, hi);
            }
        }
        Ok(())
    }

    /// A 32-bit operand loaded into `tmp`.
    fn src(&mut self, op: &Operand, tmp: Reg) -> R<Reg> {
        self.load_op(op, tmp, R12)?;
        Ok(tmp)
    }

    /// Store lo (and hi) into a place of a register-class type, or the
    /// words of a small aggregate. r2 is the address scratch, so lo and
    /// hi are not r2.
    fn store_place(&mut self, p: &Place, lo: Reg, hi: Reg) -> R<()> {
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
            return Err(err("registers into a large aggregate"));
        }
        Ok(())
    }

    /// The register a result for p is computed in.
    fn dst(&self, _p: &Place) -> Reg {
        R0
    }


    /// Write operand `op` (with layout `l`) to memory at d. d.0 is not
    /// r0, r1 or r3.
    fn op_to(&mut self, op: &Operand, l: L, d: (Reg, i32)) -> R<()> {
        if l.zst() {
            return Ok(());
        }
        if l.in_regs() || matches!(op, Operand::Const(_)) {
            self.load_op(op, R0, R1)?;
            let lo = R0;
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
            StmtKind::StorageLive(_) | StmtKind::StorageDead(_) | StmtKind::FakeRead(_) | StmtKind::Ascribe(..) | StmtKind::AscribeCall { .. } | StmtKind::AscribePlace(..) | StmtKind::Nop => Ok(()),
        }
    }

    /// Write variant v's tag at b+o (b is not r0).
    fn set_discr(&mut self, t: TyId, v: u32, b: Reg, o: i32) -> R<()> {
        if let Some((at, n, x)) = self.cx.tag_write(t, v)? {
            self.a.mov32(ANY, R0, x);
            self.st(Self::scalar_mem(n, false), R0, b, o + at as i32);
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
            Rvalue::NullaryOp(op, t) => {
                let v = self.cx.null_op(*op, *t)?;
                let rd = self.dst(p);
                self.a.mov32(ANY, rd, v);
                self.store_place(p, rd, R1)
            }
            Rvalue::Use(op) => {
                if dl.in_regs() {
                    self.load_op(op, R0, R1)?;
                    return self.store_place(p, R0, R1);
                }
                let (b, o, _) = self.addr_of(p, R2)?;
                self.op_to(op, dl, (b, o))
            }
            // a borrow for borrowck only: its temp is read by FakeRead alone
            Rvalue::Ref(BorrowKind::Fake, _) => Ok(()),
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
                self.store_place(p, rd, R1)
            }
            Rvalue::Len(q) => {
                let rd = self.dst(p);
                self.len(q, rd)?;
                self.store_place(p, rd, R1)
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
            // G234: the unsized last field of an unsized struct
            Some((&Proj::Field(f), pre)) => {
                let pre = Place { local: q.local, proj: pre.to_vec() };
                self.slice_parts(&pre)?;
                let pt = self.place_ty(&pre)?;
                let off = self.cx.field_off(pt, None, f)?;
                self.add_imm(R0, R0, off as i32);
                Ok(())
            }
            _ => Err(err("unsized place: not a deref or subslice")),
        }
    }

    fn len(&mut self, q: &Place, rd: Reg) -> R<()> {
        let qt = self.place_ty(q)?;
        if let TyKind::Array(_, n) = self.cx.tcx.kind(qt) {
            let n = *n;
            self.a.mov32(ANY, rd, n);
            return Ok(());
        }
        if let Some((Proj::Subslice { .. } | Proj::Field(_), _)) = q.proj.split_last() {
            self.slice_parts(q)?;
            self.mov(rd, R1);
            return Ok(());
        }
        let Some((Proj::Deref, pre)) = q.proj.split_last() else {
            return Err(err("Len: not an array or slice deref"));
        };
        let pre = Place { local: q.local, proj: pre.to_vec() };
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
            return Err(err("Repeat into a non-array"));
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
        if let AggKind::FatPtr(_) = k {
            let [d, n] = ops else { return Err(err("fat pointer not from [data, len]")) };
            self.load_op(d, R0, R12)?;
            self.load_op(n, R1, R12)?;
            return self.store_place(p, R0, R1);
        }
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
        if let Some(e) = self.cx.enc(t) {
            // rel = x - start; rd = rel < count ? first + rel : dataful
            self.ld(Self::scalar_mem(e.at.size as u32, false), rd, b, o + e.at.off as i32);
            self.add_imm(rd, rd, e.at.start.wrapping_neg() as i32);
            if !self.a.cmp(rd, Op2::Imm(e.at.count)) {
                self.a.mov32(ANY, LR, e.at.count);
                self.a.cmp(rd, Op2::r(LR));
            }
            self.a.it(Cond::Lo, &[false]);
            self.a.dp(Dp::Add, ANY, rd, rd, Op2::Imm(e.first));
            self.a.mov(ANY, rd, Op2::Imm(e.dataful));
            return Ok(());
        }
        match l.tag {
            Some((ts, signed)) => self.ld(Self::scalar_mem(ts as u32, signed), rd, b, o),
            None => {
                let d = match self.cx.tcx.kind(t) {
                    TyKind::Adt(a, _) => self.cx.tcx.adt(*a).variants.first().map_or(0, |v| v.discr),
                    _ => return Err(err("Discriminant of a non-enum")),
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

    /// p = a.add(b): a raw pointer plus a count of its pointee.
    fn offset(&mut self, p: &Place, a: &Operand, b: &Operand) -> R<()> {
        let t = self.op_ty(a)?;
        let e = pointee(self.cx, t)?;
        let es = self.l(e).size;
        let rd = self.dst(p);
        let ra = self.src(a, R0)?;
        match self.imm_of(b)? {
            Some(n) => self.add_imm(rd, ra, n.wrapping_mul(es) as i32),
            None => {
                let rb = self.src(b, R2)?;
                if es == 0 {
                    self.mov(rd, ra);
                } else if is_pow2(es) {
                    let sh = Shift { kind: ShiftKind::Lsl, amt: es.trailing_zeros() as u8 };
                    self.a.dp(Dp::Add, ANY, rd, ra, Op2::Reg(rb, sh));
                } else {
                    self.a.mov32(ANY, R3, es);
                    self.a.mla(rd, rb, R3, ra);
                }
            }
        }
        self.store_place(p, rd, R1)
    }

    /// p = a op b (wrapping).
    fn binop(&mut self, p: &Place, op: BinOp, a: &Operand, b: &Operand) -> R<()> {
        if op == BinOp::Offset {
            return self.offset(p, a, b);
        }
        if is_cmp(op) {
            let rd = self.dst(p);
            match self.compare(op, a, b)? {
                Some(c) => self.set_cond(c, rd),
                None => self.mov(rd, R0),
            }
            return self.store_place(p, rd, R1);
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
            }
            BinOp::Mul => {
                let ra = self.src(a, R0)?;
                let rb = self.src(b, R2)?;
                self.a.mul(ANY, rd, ra, rb);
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
            }
            _ => unreachable!(),
        }
        self.store_place(p, rd, R1)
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
            _ => return Err(err("float op floats lack")),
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
                self.call_ext(if s { "rs_mulo_i64" } else { "rs_mulo_u64" });
                // r0 = overflowed (rsrt.h); then the wrapping product,
                // a in r0:r1 and b in r2:r12 (r3 holds an unfused flag)
                self.a.cmp(R0, Op2::Imm(0));
                self.ovf_at(Cond::Ne, ovf);
                self.load_op(a, R0, R1)?;
                self.load_op(b, R2, R12)?;
                self.a.mul(ANY, LR, R1, R2);
                self.a.mla(LR, R0, R12, LR);
                self.a.mull(Mull::Umull, R0, R1, R0, R2);
                self.a.dp(Dp::Add, ANY, R1, R1, Op2::r(LR));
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
            _ => return Err(err("CheckedBinOp of an unchecked op")),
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
        match op {
            UnOp::Not if matches!(self.cx.tcx.kind(t), TyKind::Bool) => {
                self.a.dp(Dp::Eor, ANY, rd, ra, Op2::Imm(1));
            }
            UnOp::Not => {
                self.a.mvn(ANY, rd, Op2::r(ra));
            }
            UnOp::Neg if l.float.is_some() => {
                self.a.dp(Dp::Eor, ANY, rd, ra, Op2::Imm(0x8000_0000));
            }
            UnOp::Neg => {
                self.a.dp(Dp::Rsb, ANY, rd, ra, Op2::Imm(0));
            }
        }
        self.store_place(p, rd, R1)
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
                    return self.store_place(p, rd, R1);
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
                    _ => return Err(err("FloatToInt to a non-integer")),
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
                        _ => return Err(err("Unsize of a non-array pointee")),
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
                    self.store_place(p, R0, R1)?;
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
            TermKind::Goto(b) => self.goto(*b),
            // borrowck's edge only (drop elaboration removes them)
            TermKind::FalseEdge { real, .. } => self.goto(*real),
            TermKind::Drop { place, target } => {
                // the glue of the place's type, if it has one, with its
                // address (a fat pointer for an unsized place)
                let t = self.place_ty(place)?;
                if self.cx.box_dyn(t) {
                    self.drop_box_dyn(&Operand::Copy(place.clone()))?;
                } else if let Some(g) = self.cx.tcx.drop_glue_of(t) {
                    let s = self.fn_sym(g)?;
                    self.ref_of(place)?;
                    self.a.bl(s);
                }
                self.goto(*target)
            }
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
                let r = R0;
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

    /// The drop of a `Box<dyn Trait>` (data, vtable): rsrt's
    /// `rs_box_dyn_drop(data, vt)`.
    fn drop_box_dyn(&mut self, b: &Operand) -> R<()> {
        self.load_op(b, R0, R1)?;
        self.call_ext("rs_box_dyn_drop");
        Ok(())
    }

    /// A call. A virtual one (contract 3.4.6) calls method k of the
    /// vtable of `args[0]`, a `&dyn`/`&mut dyn` (data, vtable), whose data
    /// pointer is the callee's `self`; its signature is its operands' and
    /// its destination's.
    fn call(&mut self, func: &Callee, args: &[Operand], dest: &Place) -> R<()> {
        let virt = match func {
            Callee::Virtual(k, _) => Some(*k),
            _ => None,
        };
        let (params, ret, ext) = self.cx.call_sig(self.body, func, args, dest)?;
        if params.len() != args.len() {
            return Err(err("call: wrong argument count"));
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
        if let Some(k) = virt {
            // the arguments are in r0-r3 (r0: the data word); the
            // vtable is the receiver's second word: lr and r12 are free
            let (Operand::Copy(p) | Operand::Move(p)) = &args[0] else { return Err(err("virtual call: receiver not a place")) };
            let (b, o, _) = self.addr_of(p, LR)?;
            self.ld(Mem::W, R12, b, o + 4);
            self.ld(Mem::W, R12, R12, 12 + 4 * k as i32);
            self.a.blx(R12);
        } else {
            self.callee(func)?;
        }
        let dead = dest.proj.is_empty() && self.elided[dest.local.0 as usize];
        if let (Ret::Regs(_), false) = (abi.ret, dead) {
            self.store_place(dest, R0, R1)?;
        }
        Ok(())
    }

    fn callee(&mut self, func: &Callee) -> R<()> {
        match func {
            Callee::Fn(f) => {
                let s = self.fn_sym(*f)?;
                self.a.bl(s);
            }
            Callee::Ptr(op) => {
                if let Operand::Const(Const { kind: ConstKind::FnAddr(f), .. }) = op {
                    let s = self.fn_sym(*f)?;
                    self.a.bl(s);
                } else {
                    // a local, or any place (a field, through a deref): the
                    // arguments are in r0-r3; lr is saved (this fn calls)
                    // and free until the blx, r12 is addr_of's scratch
                    let (b, o) = match op {
                        Operand::Copy(p) | Operand::Move(p) if !p.proj.is_empty() => {
                            let (b, o, _) = self.addr_of(p, LR)?;
                            (b, o)
                        }
                        _ => {
                            let Some(l) = plain_local(op) else {
                                return Err(err("fn pointer call: not a place"));
                            };
                            self.local_base(l, R12)?
                        }
                    };
                    self.ld(Mem::W, R12, b, o);
                    self.a.blx(R12);
                }
            }
            Callee::Generic(..) | Callee::Trait(..) | Callee::Virtual(..) => return Err(err("a generic call reached codegen")),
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
#[cfg(all(feature = "v0", not(feature = "board")))]
fn forward_checked(body: &mut Body, uses: &[u32]) -> Vec<bool> {
    let plan = forward_plan(body, uses);
    for (i, f) in plan.iter().enumerate() {
        if let Some(f) = f {
            body.blocks[f.target].stmts.remove(0);
            if let Some(Stmt { kind: StmtKind::Assign(p, _), .. }) = body.blocks[i].stmts.last_mut() {
                *p = f.z.clone();
            }
        }
    }
    plan.iter().map(|f| f.is_some()).collect()
}

/// One forwarding rewrite (see [`forward_checked`]), for a block: the
/// checked tuple t, the target block B and the place z.
#[derive(Clone)]
pub(crate) struct Fwd {
    pub t: Local,
    pub target: usize,
    pub z: Place,
}

/// The forwarding rewrites without making them: each block's, if any.
/// (The rewrites are independent: each takes the first statement of a
/// block with one predecessor and renames the last of another.)
fn forward_plan(body: &Body, uses: &[u32]) -> Vec<Option<Fwd>> {
    let nb = body.blocks.len();
    let mut preds = alloc::vec![0u32; nb];
    for b in &body.blocks {
        for s in successors(&b.term) {
            if let Some(p) = preds.get_mut(s.0 as usize) {
                *p += 1;
            }
        }
    }
    let mut plan = alloc::vec![None; nb];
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
        plan[i] = Some(Fwd { t, target: ti, z });
    }
    plan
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

/// Every operand of the body (not a direct callee).
fn operands(body: &Body, f: &mut dyn FnMut(&Operand)) {
    for b in &body.blocks {
        for s in &b.stmts {
            if let StmtKind::Assign(_, rv) = &s.kind {
                match rv {
                    Rvalue::Use(o) | Rvalue::Repeat(o, _) | Rvalue::UnOp(_, o) | Rvalue::Cast(_, o, _) => f(o),
                    Rvalue::BinOp(_, a, c) | Rvalue::CheckedBinOp(_, a, c) | Rvalue::Subslice(_, _, a, c) => {
                        f(a);
                        f(c);
                    }
                    Rvalue::Aggregate(_, os) => os.iter().for_each(|o| f(o)),
                    Rvalue::Ref(..) | Rvalue::Discriminant(_) | Rvalue::Len(_) | Rvalue::NullaryOp(..) => {}
                }
            }
        }
        match &b.term.kind {
            TermKind::SwitchInt { discr, .. } => f(discr),
            TermKind::Call { args, .. } => args.iter().for_each(|o| f(o)),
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

/// Whether a constant is one [`hoist_plan`] looks at.
pub(crate) fn hoistable(c: &Const) -> bool {
    matches!(c.kind, ConstKind::DataAddr(_) | ConstKind::FnAddr(_))
}

/// Constant addresses (`&rs_stdout`, a spec, a fn address) used at least
/// twice, with their number of uses. The LIR makes each a pseudo-local
/// defined at entry like an argument, so the allocator can keep it in a
/// register for as long as it is needed: one movw/movt pair instead of
/// one per use.
fn hoist_plan(cx: &mut Cx, body: &Body) -> Vec<(Const, u32)> {
    let mut seen: Vec<(Const, u32)> = Vec::new();
    operands(body, &mut |o| {
        if let Operand::Const(c) = o {
            if hoistable(c) {
                match seen.iter_mut().find(|(k, _)| k == c) {
                    Some((_, n)) => *n += 1,
                    None => seen.push((c.clone(), 1)),
                }
            }
        }
    });
    seen.retain(|(c, n)| *n >= 2 && cx.l(c.ty).size == 4);
    seen
}

/// Lower one body to code (lowering v0).
#[cfg(all(feature = "v0", not(feature = "board")))]
fn lower_body(cx: &mut Cx, body: &Body) -> R<crate::codegen::thumb::asm::Code> {
    let mut body = body.clone();
    let uses0 = use_counts(&body);
    let fwd = forward_checked(&mut body, &uses0);
    let uses = use_counts(&body);
    let body = &body;
    let elided = elided(cx, body, &uses, &fwd)?;
    let ret_ty = body.locals.first().ok_or_else(|| err("a body without a return place"))?.ty;
    let params: Vec<TyId> = (1..=body.arg_count).map(|i| body.locals[i as usize].ty).collect();
    let abi = cx.abi(&params, ret_ty, false);
    let ret_indirect = abi.ret == Ret::Indirect;
    // outgoing stack arguments: the largest call's; the argument
    // scratch for unaligned aggregates: the largest call's
    let mut out = 0;
    let mut tmp = 0;
    // results returned through memory: the callee writes a buffer even
    // when nothing reads it, so an elided one keeps its slot (slot 0 is
    // sp + 0: the outgoing arguments, or the saved sret pointer)
    let mut buf = alloc::vec![false; body.locals.len()];
    for b in &body.blocks {
        if let TermKind::Call { func, args, dest, .. } = &b.term.kind {
            let (ps, r, ext) = cx.call_sig(body, func, args, dest)?;
            let abi = cx.abi(&ps, r, ext);
            out = out.max(abi.stack);
            if abi.ret == Ret::Indirect {
                if let Some(x) = buf.get_mut(dest.local.0 as usize) {
                    *x = true;
                }
            }
            let mut t = 0;
            for &p in &ps {
                let l = cx.l(p);
                if !l.in_regs() && l.align < 4 && !l.zst() {
                    t += (l.size + 3) & !3;
                }
            }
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
        let unused = (elided[i] && !buf[i]) || (uses[i] == 0 && i > body.arg_count as usize);
        if l.zst() || l.class == Class::Unsized || unused {
            slots.push(0);
            continue;
        }
        let al = l.align.max(4);
        off = (off + al - 1) & !(al - 1);
        slots.push(off as i32);
        off += (l.size + 3) & !3;
    }
    let frame = Frame::new(0, off - out, out, true);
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
        fwd,
        uses,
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

/// Code generation options.
#[derive(Clone, Copy, Debug)]
pub struct CgOpts {
    /// Lower through the LIR (virtual registers, linear scan); off:
    /// lowering v0, every local in a frame slot (`-Z regalloc=off`).
    pub regalloc: bool,
    /// A library's object (std.o for libstd.a): every fn defined here is
    /// a global symbol, and it defines the build id symbol
    /// ([`STD_ID_SYMBOL`](crate::meta::STD_ID_SYMBOL)), which an object
    /// that calls a `Foreign` fn refers to, so that a libstd.a from
    /// another rsc build fails the link (docs/rsc-m5-rmeta.md section 4).
    /// Not on the board (no library builds there yet).
    pub lib: bool,
}

impl Default for CgOpts {
    fn default() -> CgOpts {
        CgOpts { regalloc: true, lib: false }
    }
}

/// Lower one body through the LIR: None when it isn't handled yet.
/// Lowering v0 is left out of this build (no `v0` feature): what would
/// use it (`-Z regalloc=off`, a body the LIR doesn't take) is an error.
#[cfg(not(all(feature = "v0", not(feature = "board"))))]
fn lower_body(_: &mut Cx, _: &Body) -> R<crate::codegen::thumb::asm::Code> {
    Err(err("lowering v0 (-Z regalloc=off) is not in this build"))
}

fn lower_body_lir(cx: &mut Cx, body: &Body) -> R<Option<crate::codegen::thumb::asm::Code>> {
    let mut f = match isel::select(cx, body) {
        Ok(f) => f,
        Err(e) if isel::unsupported(&e) => return Ok(None),
        Err(e) => return Err(e),
    };
    let mut reserve = false;
    loop {
        let regs = lir::allocate(&mut f, reserve, &mut cx.scratch);
        cx.scratch.trim();
        let regs = regs?;
        match lir::emit(cx, &f, &regs, reserve) {
            Err(e) if !reserve && e.ends_with(lir::NO_R12) => reserve = true,
            r => return r.map(Some),
        }
    }
}

/// What [`compile`] reports about the object.
#[derive(Clone, Copy, Debug, Default)]
pub struct Stats {
    pub text: u32,
    pub functions: u32,
    /// of them, lowered through the LIR (the rest: v0)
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
    scratch: lir::Scratch,
    blobs: Vec<(Vec<u8>, Sym)>,
    defined: Vec<bool>,
    stats: Stats,
}

impl Session {
    pub fn new(opts: &CgOpts) -> Session {
        #[allow(unused_mut)]
        let mut s = Session {
            opts: *opts,
            lay: Layouts::new(),
            obj: Obj::in_memory(),
            fns: Vec::new(),
            data: Vec::new(),
            ext: Vec::new(),
            files: Vec::new(),
            locs: Vec::new(),
            scratch: lir::Scratch::default(),
            blobs: Vec::new(),
            defined: Vec::new(),
            stats: Stats::default(),
        };
        // a library's calls stay relocations, for Obj::split
        #[cfg(not(feature = "board"))]
        {
            s.obj.keep_calls = opts.lib;
        }
        s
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
            scratch: core::mem::take(&mut self.scratch),
            blobs: core::mem::take(&mut self.blobs),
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
        self.scratch = cx.scratch;
        self.blobs = cx.blobs;
    }

    /// Take in the functions and data added to the Tcx since last time:
    /// the data declared, the functions' symbols left for first use
    /// ([`Cx::fn_sym`]).
    fn declare_new(cx: &mut Cx) -> R<()> {
        cx.fns.resize(cx.tcx.fns.len(), UNDECL);
        // data is defined when code first refers to it (`data_sym`)
        cx.data.resize(cx.tcx.data.len(), UNDECL);
        Ok(())
    }

    /// Lower one body into the object. `srcs[i]` is the text of
    /// `FileId(i)`, for panic columns in chars (empty: columns in bytes).
    pub fn add_body(&mut self, tcx: &mut Tcx, body: &Body, srcs: &[&[u8]]) -> Result<(), String> {
        let opts = self.opts;
        let mut cx = self.take(tcx, srcs);
        let r = Self::declare_new(&mut cx).and_then(|_| Self::lower_one(&mut cx, body, &opts, &mut self.defined, &mut self.stats));
        self.put(cx);
        r
    }

    fn lower_one(cx: &mut Cx, b: &Body, opts: &CgOpts, defined: &mut Vec<bool>, stats: &mut Stats) -> R<()> {
        let i = b.func.0 as usize;
        if i >= cx.fns.len() || cx.tcx.fns[i].kind != FnKind::Local {
            return Err(err("body for a non-local fn"));
        }
        if defined.len() <= i {
            defined.resize(i + 1, false);
        }
        if defined[i] {
            return Err(err("two bodies for one function"));
        }
        if cx.tcx.fns[i].generics > 0 {
            return Err(err("a body for a generic fn"));
        }
        let lir = if opts.regalloc { lower_body_lir(cx, b) } else { Ok(None) };
        let code = lir
            .and_then(|c| match c {
                Some(c) => {
                    stats.lir_functions += 1;
                    Ok(c)
                }
                None => lower_body(cx, b),
            })
            .map_err(|mut e| {
                e.push_str(" (in ");
                e.push_str(&cx.tcx.fns[i].symbol);
                e.push(')');
                e
            })?;
        let sym = cx.fn_sym(b.func)?;
        cx.obj.define_fn(sym, code, 2);
        defined[i] = true;
        stats.functions += 1;
        Ok(())
    }

    /// Check that every local function has a body, add the helpers the
    /// code uses, and write the object.
    pub fn finish(self, tcx: &mut Tcx) -> Result<(Vec<u8>, Stats), String> {
        #[cfg(not(feature = "board"))]
        if self.opts.lib {
            return self.finish_lib(tcx);
        }
        self.finish_obj(tcx).map(|(mut o, st)| (o.to_vec(), st))
    }

    /// [`finish`](Session::finish)'s object, not yet written: the caller
    /// streams it to its file ([`Obj::write`]), so the board never holds
    /// its bytes (G198: std_btree's 108 KiB was mapped above the ATRANS
    /// block's top as codegen ended, and grew the block). Not for a
    /// library (`opts.lib`: its archive is built from the bytes).
    pub fn finish_obj(self, tcx: &mut Tcx) -> Result<(Obj, Stats), String> {
        self.close(tcx)
    }

    #[cfg(not(feature = "board"))]
    fn finish_lib(self, tcx: &mut Tcx) -> Result<(Vec<u8>, Stats), String> {
        let (obj, stats) = self.close(tcx)?;
        Ok((crate::codegen::elf::archive(&obj.split(crate::meta::STD_ID_SYMBOL)), stats))
    }

    /// The checks and the helpers: the object complete.
    fn close(mut self, tcx: &mut Tcx) -> Result<(Obj, Stats), String> {
        let mut cx = self.take(tcx, &[]);
        Self::declare_new(&mut cx)?;
        for i in 0..cx.tcx.fns.len() {
            // a fn some body refers to (a generic one has no symbol: only
            // its instances have code); std's unused stay undecoded
            if cx.fns[i] == UNDECL {
                continue;
            }
            let f = &cx.tcx.fns[i];
            if f.kind == FnKind::Local && !self.defined.get(i).copied().unwrap_or(false) {
                let mut e = err("no body for ");
                e.push_str(&f.symbol);
                return Err(e);
            }
        }
        if let Some(e) = cx.tcx.lang.entry {
            if let Some(&s) = cx.fns.get(e.0 as usize).filter(|&&s| s != UNDECL) {
                cx.obj.set_bind(s, Bind::Global);
            }
        }
        #[cfg(not(feature = "board"))]
        if self.opts.lib {
            let id = crate::meta::STD_ID_SYMBOL;
            for (i, &d) in self.defined.iter().enumerate() {
                if d {
                    cx.obj.set_bind(cx.fns[i], Bind::Global);
                }
            }
            let s = cx.obj.declare(id.as_bytes(), Bind::Global);
            cx.obj.define_data(s, Sec::Rodata, &[0; 4], 4);
            // G257: every static, used here or not: a program may refer to it
            for i in 0..cx.tcx.data.len() {
                if matches!(cx.tcx.data[i], DataDef::Static { .. }) {
                    cx.data_sym(DataId(i as u32))?;
                }
            }
        }
        let mut stats = self.stats;
        stats.text = cx.obj.text_len();
        Ok((cx.obj, stats))
    }
}

/// G257: a library static's symbol (`i` its data id): global in the
/// library's object, an external reference in a program's.
fn static_name(i: usize) -> String {
    crate::sema::cat(&["rs.static.", &crate::sema::num(i as u64)])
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
