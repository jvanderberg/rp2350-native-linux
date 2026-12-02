//! The compiler-known `Clone::clone` (traits::clone_builtin): each such
//! type gets a synthesized `rs.clone.N(&T) -> T`. A Copy value is copied;
//! a tuple, array, struct or enum (`#[derive(Clone)]`) is rebuilt from its
//! fields' clones, each a copy or a `Clone::clone` call (a user impl, or
//! the field type's own `rs.clone.M`).
//!
//! Likewise `Default::default` (traits::default_builtin): `rs.default.N()
//! -> T`, zero for a scalar, `""`, None, a tuple or array of defaults, a
//! `#[derive(Default)]` struct of its fields' defaults (each a value or a
//! `Default::default` call) or enum's `#[default]` variant.

use alloc::vec::Vec;

use super::fmt::new_synth;
use super::*;
use crate::sema::FnSrc;

/// Arrays longer than this are cloned with a loop rather than unrolled.
const UNROLL: u32 = 16;

/// The synthesized `Clone::clone` of `ty`: `fn(&T) -> T`.
pub fn clone_fn(s: &mut Sema, ty: TyId) -> FnId {
    if let Some(f) = super::fmt::cached(s, FnSrc::Clone(ty)) {
        return f;
    }
    let r = s.tcx.intern(TyKind::Ref(Mutbl::Not, ty));
    let name = cat(&["rs.clone.", &crate::sema::num(ty.0 as u64)]);
    let f = new_synth(s, &name, alloc::vec![r], ty, FnSrc::Clone(ty));
    // `fn<'1, 'a..>(&'1 T<'a..>) -> T<'a..>`: the result's regions are the
    // argument's (fresh_regions would make them 'static)
    if let Some(sr) = &mut s.tcx.fns[f.0 as usize].regions {
        let k = (sr.refs.len() - 1) / 2;
        for j in 0..k {
            sr.refs[1 + k + j] = sr.refs[1 + j];
        }
    }
    f
}

/// The synthesized `Default::default` of `ty`: `fn() -> T`.
pub fn default_fn(s: &mut Sema, ty: TyId) -> FnId {
    if let Some(f) = super::fmt::cached(s, FnSrc::Default(ty)) {
        return f;
    }
    let name = cat(&["rs.default.", &crate::sema::num(ty.0 as u64)]);
    let f = new_synth(s, &name, Vec::new(), ty, FnSrc::Default(ty));
    f
}

/// The derived `Hash::hash::<H>` of `ty` (contract 3.3): `fn(&T, &mut H)`.
pub fn hash_fn(s: &mut Sema, ty: TyId, h: TyId) -> FnId {
    if let Some(f) = super::fmt::cached(s, FnSrc::Hash(ty, h)) {
        return f;
    }
    let r = s.tcx.intern(TyKind::Ref(Mutbl::Not, ty));
    let m = s.tcx.intern(TyKind::Ref(Mutbl::Mut, h));
    let name = cat(&["rs.hash.", &crate::sema::num(ty.0 as u64)]);
    new_synth(s, &name, alloc::vec![r, m], s.p.unit, FnSrc::Hash(ty, h))
}

/// The body of `rs.hash.N` (`_1: &T`, `_2: &mut H`), as rustc derives it:
/// an enum's discriminant first (an isize), then the fields in order,
/// each `Hash::hash(&field, &mut *_2)`.
pub fn build_hash(s: &mut Sema, ast: &Ast, t: &Tables, f: FnId, ty: TyId, h: TyId) -> Body {
    let sp = Sp::default();
    let p = s.p;
    let mut b = B::new(s, ast, t, f, FileId(0), sp, p.unit);
    let rt = b.ty(TyKind::Ref(Mutbl::Not, ty));
    let mt = b.ty(TyKind::Ref(Mutbl::Mut, h));
    b.new_local(rt, LocalKind::Arg, false, None, sp);
    b.new_local(mt, LocalKind::Arg, false, None, sp);
    b.body.arg_count = 2;
    let me = proj(&Place::local(Local(1)), Proj::Deref);
    let TyKind::Adt(a, args) = b.s.tcx.kind(ty).clone() else { unreachable!() };
    let def = b.s.tcx.adt(a);
    let enm = def.kind == AdtKind::Enum;
    let shapes: Vec<(u64, u32)> = def.variants.iter().map(|v| (v.discr as u64, v.fields.len() as u32)).collect();
    let hash = |b: &mut B, pl: Place, ft: TyId| {
        let Some(decl) = b.s.hash_lang[1] else { return };
        let c = b.s.callee(FnId(decl), alloc::vec![ft, h]);
        let r = b.ty(TyKind::Ref(Mutbl::Not, ft));
        let x = b.rv_temp(Rvalue::Ref(BorrowKind::Shared, pl), r, sp);
        let st = b.rv_temp(Rvalue::Ref(BorrowKind::Mut, proj(&Place::local(Local(2)), Proj::Deref)), mt, sp);
        let u = b.temp(p.unit, sp);
        b.call_into(c, alloc::vec![Operand::Move(Place::local(x)), Operand::Move(Place::local(st))], Place::local(u), false, sp);
    };
    let join = b.new_block();
    if enm {
        let d = b.rv_temp(Rvalue::Discriminant(me.clone()), p.isize_, sp);
        hash(&mut b, Place::local(d), p.isize_);
        let mut targets = Vec::new();
        let mut arms = Vec::new();
        for &(discr, _) in shapes.iter() {
            let bb = b.new_block();
            targets.push((discr, bb));
            arms.push(bb);
        }
        let otherwise = targets.pop().map_or(join, |x| x.1);
        b.term(TermKind::SwitchInt { discr: Operand::Copy(Place::local(d)), targets, otherwise }, sp);
        for (v, bb) in arms.into_iter().enumerate() {
            b.cur = bb;
            for i in 0..shapes[v].1 {
                let ft = b.s.tcx.field_ty(a, &args, v as u32, i);
                hash(&mut b, proj(&proj(&me, Proj::Downcast(v as u32)), Proj::Field(i)), ft);
            }
            b.goto(join, sp);
        }
    } else {
        for i in 0..shapes.first().map_or(0, |x| x.1) {
            let ft = b.s.tcx.field_ty(a, &args, 0, i);
            hash(&mut b, proj(&me, Proj::Field(i)), ft);
        }
        b.goto(join, sp);
    }
    b.cur = join;
    b.assign(Place::local(RETURN_PLACE), Rvalue::Use(b.c_unit()), sp);
    b.term(TermKind::Return, sp);
    b.finish()
}

/// The compiler-known `From::from` of scalar `a` to `b`: `fn(A) -> B`.
pub fn from_fn(s: &mut Sema, a: TyId, b: TyId) -> FnId {
    if let Some(f) = super::fmt::cached(s, FnSrc::From(a, b)) {
        return f;
    }
    let name = cat(&["rs.from.", &crate::sema::num(a.0 as u64), ".", &crate::sema::num(b.0 as u64)]);
    let f = new_synth(s, &name, alloc::vec![a], b, FnSrc::From(a, b));
    f
}

/// The compiler-known std::ops impl `k` (Sema::op_k) of primitive `ty`:
/// `rs.op.K.N`, taking its caller's location last, as a `#[track_caller]`
/// fn (mono passes a generic body's; its checks panic there).
#[inline(never)]
pub fn op_fn(s: &mut Sema, ty: TyId, rhs: TyId, k: u32) -> FnId {
    let src = FnSrc::Op(ty, rhs.0 << 5 | k);
    if let Some(f) = super::fmt::cached(s, src) {
        return f;
    }
    let p = s.p;
    // `(T, R) -> T`, `(T) -> T`, `(&mut T, R)`; the location last
    let mut params = alloc::vec![ty, rhs, p.ptr_c];
    let mut ret = ty;
    if k == 5 || k == 6 {
        params.remove(0);
    } else if (7..12).contains(&k) || k >= 17 {
        params[0] = s.tcx.intern(TyKind::Ref(Mutbl::Mut, ty));
        ret = p.unit;
    }
    // (`rs.op`, `rs.op.1`, ..: unique_symbol numbers them)
    let f = new_synth(s, "rs.op", params, ret, src);
    s.track_caller.insert(f);
    f
}

/// G48: tuple struct or variant `v` of `a`'s constructor as a fn
/// (`.map(Some)`): `rs.ctor.N`, generic over the ADT's parameters. A field's
/// reference is `'static` (the ADT has no lifetimes: the caller checks).
pub fn ctor_fn(s: &mut Sema, a: AdtId, v: u32) -> FnId {
    let args: Vec<TyId> = (0..s.tcx.adt(a).generics).map(|i| s.tcx.intern(TyKind::Param(i))).collect();
    let ty = s.tcx.intern(TyKind::Adt(a, args.clone()));
    if let Some(f) = super::fmt::cached(s, FnSrc::Ctor(ty, v)) {
        return f;
    }
    let n = s.tcx.adt(a).variants[v as usize].fields.len() as u32;
    let ps = (0..n).map(|i| s.tcx.field_ty(a, &args, v, i)).collect();
    let f = new_synth(s, "rs.ctor", ps, ty, FnSrc::Ctor(ty, v));
    let fd = &mut s.tcx.fns[f.0 as usize];
    fd.generics = args.len() as u32;
    if let Some(r) = fd.regions.as_mut() {
        *r = crate::ty::SigRegions { refs: alloc::vec![0; r.refs.len()], ..Default::default() };
    }
    f
}

/// G82: the body of an impl's associated const fn: its value.
pub fn build_const_fn(s: &mut Sema, ast: &Ast, t: &Tables, f: FnId, c: crate::sema::ConstId) -> Body {
    let sp = Sp::default();
    let ret = s.tcx.func(f).ret;
    let file = s.tcx.func(f).file;
    let mut b = B::new(s, ast, t, f, file, sp, ret);
    let v = b.s.const_value(c).unwrap_or(CVal::Agg(Vec::new()));
    b.cval_into(Place::local(RETURN_PLACE), &v, ret, sp);
    b.term(TermKind::Return, sp);
    b.finish()
}

/// G93: str's compiler-known method `k` (`len`, `is_empty`, `as_bytes`)
/// as a fn, `rs.str_fn.K`: `fn(&str) -> usize | bool | &[u8]`.
pub fn str_fn(s: &mut Sema, k: u8) -> FnId {
    if let Some(f) = super::fmt::cached(s, FnSrc::StrFn(k)) {
        return f;
    }
    let p = s.p;
    let ret = [p.usize_, p.bool_, p.bytes_ref][k as usize];
    let f = new_synth(s, "rs.str_fn", alloc::vec![p.str_ref], ret, FnSrc::StrFn(k));
    // `as_bytes`: `fn<'a>(&'a str) -> &'a [u8]`, as elided
    s.tcx.fns[f.0 as usize].regions = Some(crate::ty::SigRegions { count: 1, refs: alloc::vec![1, (k == 2) as u32], elided: alloc::vec![1], ..Default::default() });
    f
}

/// The body of a compiler-known scalar fn: `From::from` (a cast) or
/// operator `k` (with its caller's location last: `_1`, `_2` the
/// operands).
pub fn build_prim(s: &mut Sema, ast: &Ast, t: &Tables, f: FnId, src: FnSrc) -> Body {
    let sp = Sp::default();
    if let FnSrc::From(a, ty) = src {
        if let TyKind::Array(el, _) = *s.tcx.kind(a) {
            return build_array_from(s, ast, t, f, a, el, ty);
        }
    }
    let ps = s.tcx.func(f).params.clone();
    let ret = s.tcx.func(f).ret;
    let mut b = B::new(s, ast, t, f, FileId(0), sp, ret);
    for &pt in &ps {
        b.new_local(pt, LocalKind::Arg, false, None, sp);
    }
    let n = ps.len() as u32;
    b.body.arg_count = n;
    let x = Place::local(Local(1));
    if let FnSrc::StrFn(k) = src {
        // (as the method's: the bytes, their length)
        let bytes = b.s.p.bytes_ref;
        let l = b.rv_temp(Rvalue::Cast(CastKind::PtrToPtr, Operand::Copy(x.clone()), bytes), bytes, sp);
        let rv = match k {
            2 => Rvalue::Use(Operand::Move(Place::local(l))),
            0 => Rvalue::Len(proj(&Place::local(l), Proj::Deref)),
            _ => {
                let n = b.rv_temp(Rvalue::Len(proj(&Place::local(l), Proj::Deref)), b.s.p.usize_, sp);
                Rvalue::BinOp(BinOp::Eq, Operand::Move(Place::local(n)), b.c_usize(0))
            }
        };
        b.assign(Place::local(RETURN_PLACE), rv, sp);
        b.term(TermKind::Return, sp);
        return b.finish();
    }
    let (dest, rv) = match src {
        FnSrc::Op(ty, rk) => {
            let k = rk & 31;
            b.caller_loc = Some(Local(n));
            let y = Operand::Copy(Place::local(Local(2)));
            if k == 6 || k == 5 && !matches!(b.s.tcx.kind(ty), TyKind::Int(_)) {
                (Place::local(RETURN_PLACE), Rvalue::UnOp(if k == 5 { UnOp::Neg } else { UnOp::Not }, Operand::Copy(x)))
            } else if k == 5 {
                // an int's `-x` as a checked `0 - x` (its overflow panic
                // worded as a subtraction's: the plan's section 7 needn't
                // match rustc's wording; unop stays inline in its one caller)
                let z = b.c_int(ty, 0);
                (Place::local(RETURN_PLACE), b.binop(AB::Sub, z, Operand::Copy(x), ty, sp))
            } else {
                // `*_1 op= _2` (k 7..12, 17..): the place `*_1`
                let asg = (7..12).contains(&k) || k >= 17;
                let d = if asg { proj(&x, Proj::Deref) } else { Place::local(RETURN_PLACE) };
                let a = if asg { d.clone() } else { x };
                // (k's operator; Neg and Not's slots unused)
                use AB::*;
                const OPS: [AB; 22] = [Add, Sub, Mul, Div, Rem, Add, Add, Add, Sub, Mul, Div, Rem, BitXor, BitAnd, BitOr, Shl, Shr, BitXor, BitAnd, BitOr, Shl, Shr];
                let op = OPS[k as usize % 22];
                (d, b.binop(op, Operand::Copy(a), y, ty, sp))
            }
        }
        // G48: the constructor, of its arguments
        FnSrc::Ctor(ty, v) => {
            let TyKind::Adt(a, args) = b.s.tcx.kind(ty).clone() else { unreachable!() };
            let ops = (1..=n).map(|i| Operand::Move(Place::local(Local(i)))).collect();
            (Place::local(RETURN_PLACE), Rvalue::Aggregate(AggKind::Adt(a, v, args), ops))
        }
        _ => {
            // From: lossless, int/bool/char to int/char, int to float, f32
            // to f64
            let kind = match (b.s.tcx.kind(ps[0]), b.s.tcx.kind(ret)) {
                (TyKind::Float(_), _) => CastKind::FloatToFloat,
                (_, TyKind::Float(_)) => CastKind::IntToFloat,
                _ => CastKind::IntToInt,
            };
            (Place::local(RETURN_PLACE), Rvalue::Cast(kind, Operand::Move(x), ret))
        }
    };
    b.assign(dest, rv, sp);
    b.term(TermKind::Return, sp);
    b.finish()
}

pub fn build_default(s: &mut Sema, ast: &Ast, t: &Tables, f: FnId, ty: TyId) -> Body {
    let sp = Sp::default();
    let mut b = B::new(s, ast, t, f, FileId(0), sp, ty);
    b.push_scope();
    b.default_into(Place::local(RETURN_PLACE), ty, true, sp);
    b.pop_scope(sp);
    b.term(TermKind::Return, sp);
    b.finish()
}

pub fn build_clone(s: &mut Sema, ast: &Ast, t: &Tables, f: FnId, ty: TyId) -> Body {
    let sp = Sp::default();
    let r = s.tcx.intern(TyKind::Ref(Mutbl::Not, ty));
    let mut b = B::new(s, ast, t, f, FileId(0), sp, ty);
    let a = b.new_local(r, LocalKind::Arg, false, None, sp);
    b.body.arg_count = 1;
    b.push_scope();
    let src = proj(&Place::local(a), Proj::Deref);
    b.clone_into(Place::local(RETURN_PLACE), src, ty, true, sp);
    b.pop_scope(sp);
    b.term(TermKind::Return, sp);
    b.finish()
}

impl<'a> B<'a> {
    /// `dest = src.clone()`, `src` of type `ty`. `top`: an ADT is rebuilt
    /// here (not by a call to its own `rs.clone.N`).
    fn clone_into(&mut self, dest: Place, src: Place, ty: TyId, top: bool, span: Sp) {
        if self.s.tcx.is_copy_in(ty, 0) {
            self.assign(dest, Rvalue::Use(Operand::Copy(src)), span);
            return;
        }
        match self.s.tcx.kind(ty).clone() {
            TyKind::Tuple(ts) => {
                let ops = ts.iter().enumerate().map(|(i, &t)| self.clone_val(proj(&src, Proj::Field(i as u32)), t, span)).collect();
                self.assign(dest, Rvalue::Aggregate(AggKind::Tuple, ops), span);
            }
            TyKind::Array(el, n) if n <= UNROLL => {
                let ops = (0..n).map(|k| self.clone_val(proj(&src, Proj::ConstIndex { offset: k, min_length: n, from_end: false }), el, span)).collect();
                self.assign(dest, Rvalue::Aggregate(AggKind::Array(el), ops), span);
            }
            TyKind::Array(..) => {
                self.s.unsupported(self.file, span, "cloning an array of more than 16 elements that aren't Copy");
            }
            TyKind::Adt(a, args) if top => self.clone_adt(dest, src, a, &args, span),
            // (G217: a closure's environment, capture by capture)
            TyKind::Closure(c, xs) if top => {
                let ts = self.s.tcx.upvar_tys(c, &xs);
                let ops = ts.iter().enumerate().map(|(i, &t)| self.clone_val(proj(&src, Proj::Field(i as u32)), t, span)).collect();
                self.assign(dest, Rvalue::Aggregate(AggKind::Closure(c, xs), ops), span);
            }
            _ => {
                let o = self.clone_call(src, ty, span);
                self.assign(dest, Rvalue::Use(o), span);
            }
        }
    }

    /// The clone of `src` (type `ty`) as an operand.
    fn clone_val(&mut self, src: Place, ty: TyId, span: Sp) -> Operand {
        if self.s.tcx.is_copy_in(ty, 0) {
            return Operand::Copy(src);
        }
        let l = self.temp(ty, span);
        self.clone_into(Place::local(l), src, ty, false, span);
        Operand::Move(Place::local(l))
    }

    /// `src.clone()` as an operand (`vec![x; n]`): a copy, or a
    /// `Clone::clone` call (an instance's, in a generic body).
    pub(super) fn clone_of(&mut self, src: Place, ty: TyId, span: Sp) -> Operand {
        let cp = self.s.tcx.func(self.body.func).copy_params;
        if self.s.tcx.is_copy_in(ty, cp) {
            return Operand::Copy(src);
        }
        self.clone_call(src, ty, span)
    }

    /// `Clone::clone(&src)`: a user impl, or `ty`'s own `rs.clone.N`.
    fn clone_call(&mut self, src: Place, ty: TyId, span: Sp) -> Operand {
        let Some(tr) = self.s.clone_trait else { return Operand::Copy(src) };
        let decl = self.s.traits[tr as usize].items[0].decl;
        let c = self.s.callee(decl, alloc::vec![ty]);
        let rt = self.ty(TyKind::Ref(Mutbl::Not, ty));
        let r = self.rv_temp(Rvalue::Ref(BorrowKind::Shared, src), rt, span);
        let l = self.temp(ty, span);
        self.call_into(c, alloc::vec![Operand::Move(Place::local(r))], Place::local(l), false, span);
        Operand::Move(Place::local(l))
    }

    /// A struct from its fields' clones; an enum by discriminant, each
    /// variant from its fields' clones.
    fn clone_adt(&mut self, dest: Place, src: Place, a: crate::ty::AdtId, args: &[TyId], span: Sp) {
        let p = self.s.p;
        let def = self.s.tcx.adt(a);
        let kind = def.kind;
        let shapes: Vec<(u64, usize)> = def.variants.iter().map(|v| (v.discr as u64, v.fields.len())).collect();
        let fields = |b: &mut Self, from: Place, v: u32, n: usize| -> Vec<Operand> {
            (0..n as u32).map(|i| {
                let ft = b.s.tcx.field_ty(a, args, v, i);
                b.clone_val(proj(&from, Proj::Field(i)), ft, span)
            }).collect()
        };
        if kind != AdtKind::Enum {
            let n = shapes.first().map(|s| s.1).unwrap_or(0);
            let ops = fields(self, src, 0, n);
            self.assign(dest, Rvalue::Aggregate(AggKind::Adt(a, 0, args.to_vec()), ops), span);
            return;
        }
        if shapes.is_empty() {
            return;
        }
        let d = self.rv_temp(Rvalue::Discriminant(src.clone()), p.isize_, span);
        let join = self.new_block();
        let mut targets = Vec::new();
        let mut arms = Vec::new();
        for (v, &(discr, n)) in shapes.iter().enumerate() {
            let bb = self.new_block();
            targets.push((discr, bb));
            arms.push((v as u32, n, bb));
        }
        // the last variant is the otherwise target
        let (_, last) = targets.pop().unwrap_or((0, join));
        self.term(TermKind::SwitchInt { discr: Operand::Move(Place::local(d)), targets, otherwise: last }, span);
        for (v, n, bb) in arms {
            self.cur = bb;
            let ops = fields(self, proj(&src, Proj::Downcast(v)), v, n);
            self.assign(dest.clone(), Rvalue::Aggregate(AggKind::Adt(a, v, args.to_vec()), ops), span);
            self.goto(join, span);
        }
        self.cur = join;
    }
}

impl<'a> B<'a> {
    /// `dest = <ty as Default>::default()`. `top`: a derived ADT is built
    /// here (not by a call to its own `rs.default.N`).
    fn default_into(&mut self, dest: Place, ty: TyId, top: bool, span: Sp) {
        let rv = match self.s.tcx.kind(ty).clone() {
            TyKind::Int(_) | TyKind::Bool | TyKind::Char => Rvalue::Use(self.c_int(ty, 0)),
            TyKind::Float(_) => Rvalue::Use(Operand::Const(Const { ty, kind: ConstKind::Float(0) })),
            TyKind::Ref(..) => Rvalue::Use(self.c_str(b"")),
            TyKind::Tuple(ts) => Rvalue::Aggregate(AggKind::Tuple, ts.iter().map(|&t| self.default_val(t, span)).collect()),
            // (core's Default for arrays: up to 32 elements)
            TyKind::Array(el, n) if self.s.tcx.is_copy_in(el, 0) && n > 0 => Rvalue::Repeat(self.default_val(el, span), n),
            TyKind::Array(el, n) => Rvalue::Aggregate(AggKind::Array(el), (0..n).map(|_| self.default_val(el, span)).collect()),
            TyKind::Adt(a, args) if Some(a) == self.s.tcx.lang.option || top && self.s.adtinfo[a.0 as usize].derive_default.is_some() => {
                let def = self.s.tcx.adt(a);
                // Option's None; a struct's fields, an enum's unit variant
                let v = match self.s.adtinfo[a.0 as usize].derive_default {
                    Some(v) => v,
                    None => def.variants.iter().position(|v| v.fields.is_empty()).unwrap_or(0) as u32,
                };
                let n = if def.kind == AdtKind::Enum { 0 } else { def.variants.first().map_or(0, |v| v.fields.len()) as u32 };
                let ops = (0..n).map(|i| {
                    let ft = self.s.tcx.field_ty(a, &args, v, i);
                    self.default_val(ft, span)
                }).collect();
                Rvalue::Aggregate(AggKind::Adt(a, v, args), ops)
            }
            _ => {
                // a user impl, or a field type's own rs.default.M
                let Some(tr) = self.s.default_trait else { return };
                let decl = self.s.traits[tr as usize].items[0].decl;
                let c = self.s.callee(decl, alloc::vec![ty]);
                self.call_into(c, Vec::new(), dest, false, span);
                return;
            }
        };
        self.assign(dest, rv, span);
    }

    fn default_val(&mut self, ty: TyId, span: Sp) -> Operand {
        let l = self.temp(ty, span);
        self.default_into(Place::local(l), ty, false, span);
        Operand::Move(Place::local(l))
    }
}

/// The compiler-known `From<[T; N]>` of a Vec, HashMap or HashSet
/// (Sema::from_array_elem): `FromIterator::from_iter(a)`, over the
/// array's IntoIterator (G3a).
fn build_array_from(s: &mut Sema, ast: &Ast, t: &Tables, f: FnId, arr: TyId, el: TyId, ty: TyId) -> Body {
    let sp = Sp::default();
    let mut b = B::new(s, ast, t, f, FileId(0), sp, ty);
    let a = b.new_local(arr, LocalKind::Arg, false, None, sp);
    b.body.arg_count = 1;
    if let Some(crate::sema::Def::Trait(fi)) = b.s.std_item(b"iter", b"FromIterator", crate::sema::Ns::Type) {
        let decl = b.s.traits[fi as usize].items[0].decl;
        // `[Self, A, T]`, then T's bound's hidden IntoIter
        let mut args = alloc::vec![ty, el, arr];
        if let (Some(ii), true) = (b.s.iter_lang[2], b.s.tcx.func(decl).generics > 3) {
            let it = b.s.project(arr, ii, &[], 1, &[]).unwrap_or(arr);
            args.push(it);
        }
        let callee = b.s.callee(decl, args);
        b.call_into(callee, alloc::vec![Operand::Move(Place::local(a))], Place::local(RETURN_PLACE), false, sp);
    }
    b.term(TermKind::Return, sp);
    b.finish()
}
