//! The compiler-known `PartialOrd::partial_cmp` and `Ord::cmp`
//! (traits::eq_builtin): each such type gets a synthesized
//! `rs.pcmp.N(&T, &T) -> Option<Ordering>` or `rs.cmp.N(&T, &T) ->
//! Ordering`. Scalars compare with `Lt`/`Ne` (a float with neither less,
//! greater nor equal is `None`); tuples, arrays and structs field by field,
//! the first unequal deciding; slices and `str` likewise, then by length;
//! an enum by discriminant, then the fields of the variant both have.
//! Nested ADTs call their own `partial_cmp`/`cmp` (a user impl, or theirs).

use alloc::vec::Vec;

use super::fmt::new_synth;
use super::*;
use crate::sema::FnSrc;

/// Ordering's variants, in declaration order (std::cmp).
const LESS: u32 = 0;
const EQUAL: u32 = 1;
const GREATER: u32 = 2;

/// `rs.pcmp.N` (`partial`) or `rs.cmp.N` of `ty`.
pub fn cmp_fn(s: &mut Sema, ty: TyId, partial: bool) -> FnId {
    if let Some(&(_, _, f)) = s.cmp_fns.iter().find(|x| x.0 == ty && x.1 == partial) {
        return f;
    }
    let r = s.tcx.intern(TyKind::Ref(Mutbl::Not, ty));
    let ret = ord_ty(s, partial);
    let name = cat(&[if partial { "rs.pcmp." } else { "rs.cmp." }, &crate::sema::num(ty.0 as u64)]);
    let f = new_synth(s, &name, alloc::vec![r, r], ret, FnSrc::Cmp(ty, partial));
    s.cmp_fns.push((ty, partial, f));
    f
}

/// `Ordering`, or `Option<Ordering>`.
fn ord_ty(s: &mut Sema, partial: bool) -> TyId {
    let o = s.tcx.intern(TyKind::Adt(s.ordering.expect("std::cmp"), Vec::new()));
    match (partial, s.tcx.lang.option) {
        (true, Some(opt)) => s.tcx.intern(TyKind::Adt(opt, alloc::vec![o])),
        _ => o,
    }
}

/// Option's `Some` and `None` variants.
fn option_variants(s: &Sema) -> (crate::ty::AdtId, u32, u32) {
    let opt = s.tcx.lang.option.expect("std-lite's Option");
    let vs = &s.tcx.adt(opt).variants;
    let some = vs.iter().position(|v| s.sy.get(v.name) == b"Some").unwrap_or(1) as u32;
    (opt, some, 1 - some)
}

pub fn build_cmp(s: &mut Sema, ast: &Ast, t: &Tables, f: FnId, ty: TyId, partial: bool) -> Body {
    let sp = Sp::default();
    let r = s.tcx.intern(TyKind::Ref(Mutbl::Not, ty));
    let ret = ord_ty(s, partial);
    let mut b = B::new(s, ast, t, f, FileId(0), sp, ret);
    let a = b.new_local(r, LocalKind::Arg, false, None, sp);
    let c = b.new_local(r, LocalKind::Arg, false, None, sp);
    b.body.arg_count = 2;
    b.push_scope();
    let cx = Cx { partial, out: b.new_block() };
    let x = proj(&Place::local(a), Proj::Deref);
    let y = proj(&Place::local(c), Proj::Deref);
    b.cmp_inline(&cx, x, y, ty, true, sp);
    b.ret_ord(&cx, EQUAL, sp);
    b.cur = cx.out;
    b.pop_scope(sp);
    b.term(TermKind::Return, sp);
    b.finish()
}

struct Cx {
    partial: bool,
    /// Where a decided comparison goes (its value in the return place).
    out: Bb,
}

impl<'a> B<'a> {
    /// The current block continues in a new one if `flag` is false; true
    /// goes to a new block left current. Returns the false one.
    fn when(&mut self, flag: Local, span: Sp) -> Bb {
        let yes = self.new_block();
        let no = self.new_block();
        self.term(TermKind::SwitchInt { discr: Operand::Move(Place::local(flag)), targets: alloc::vec![(0, no)], otherwise: yes }, span);
        self.cur = yes;
        no
    }

    /// Returns Ordering variant `v` (in `Some` if partial).
    fn ret_ord(&mut self, cx: &Cx, v: u32, span: Sp) {
        let oa = self.s.ordering.expect("std::cmp");
        let ot = self.ty(TyKind::Adt(oa, Vec::new()));
        let val = Rvalue::Aggregate(AggKind::Adt(oa, v, Vec::new()), Vec::new());
        if cx.partial {
            let (opt, some, _) = option_variants(self.s);
            let o = self.rv_temp(val, ot, span);
            self.assign(Place::local(RETURN_PLACE), Rvalue::Aggregate(AggKind::Adt(opt, some, alloc::vec![ot]), alloc::vec![Operand::Move(Place::local(o))]), span);
        } else {
            self.assign(Place::local(RETURN_PLACE), val, span);
        }
        self.goto(cx.out, span);
    }

    /// `x` against `y` (operands of a scalar type): Less if `x < y`, else
    /// Greater if they differ (a float: `None` if unordered).
    fn cmp_scalar(&mut self, cx: &Cx, x: Operand, y: Operand, float: bool, span: Sp) {
        let p = self.s.p;
        let lt = self.rv_temp(Rvalue::BinOp(BinOp::Lt, x.clone(), y.clone()), p.bool_, span);
        let next = self.when(lt, span);
        self.ret_ord(cx, LESS, span);
        self.cur = next;
        if !float {
            let ne = self.rv_temp(Rvalue::BinOp(BinOp::Ne, x, y), p.bool_, span);
            let next = self.when(ne, span);
            self.ret_ord(cx, GREATER, span);
            self.cur = next;
            return;
        }
        let gt = self.rv_temp(Rvalue::BinOp(BinOp::Gt, x.clone(), y.clone()), p.bool_, span);
        let next = self.when(gt, span);
        self.ret_ord(cx, GREATER, span);
        self.cur = next;
        let ne = self.rv_temp(Rvalue::BinOp(BinOp::Ne, x, y), p.bool_, span);
        let next = self.when(ne, span);
        let (opt, _, none) = option_variants(self.s);
        let ot = self.ty(TyKind::Adt(self.s.ordering.expect("std::cmp"), Vec::new()));
        self.assign(Place::local(RETURN_PLACE), Rvalue::Aggregate(AggKind::Adt(opt, none, alloc::vec![ot]), Vec::new()), span);
        self.goto(cx.out, span);
        self.cur = next;
    }

    /// Compares places `x` and `y` of type `ty`: a decided comparison
    /// goes to `cx.out`; equal continues in the current block. `top`: the
    /// ADT itself is compared here.
    fn cmp_inline(&mut self, cx: &Cx, x: Place, y: Place, ty: TyId, top: bool, span: Sp) {
        let p = self.s.p;
        match self.s.tcx.kind(ty).clone() {
            TyKind::Int(_) | TyKind::Bool | TyKind::Char => self.cmp_scalar(cx, Operand::Copy(x), Operand::Copy(y), false, span),
            TyKind::Float(_) => self.cmp_scalar(cx, Operand::Copy(x), Operand::Copy(y), true, span),
            TyKind::RawPtr(..) | TyKind::FnPtr(..) => self.s.unsupported(self.file, span, "ordering raw or fn pointers"),
            TyKind::Ref(_, inner) if *self.s.tcx.kind(inner) == TyKind::Str => self.cmp_str(cx, Operand::Copy(x), Operand::Copy(y), span),
            TyKind::Ref(_, inner) => self.cmp_inline(cx, proj(&x, Proj::Deref), proj(&y, Proj::Deref), inner, false, span),
            TyKind::Str => {
                let sr = p.str_ref;
                let ra = self.rv_temp(Rvalue::Ref(BorrowKind::Shared, x), sr, span);
                let rb = self.rv_temp(Rvalue::Ref(BorrowKind::Shared, y), sr, span);
                self.cmp_str(cx, Operand::Move(Place::local(ra)), Operand::Move(Place::local(rb)), span);
            }
            TyKind::Tuple(ts) => {
                for (i, &t) in ts.iter().enumerate() {
                    self.cmp_inline(cx, proj(&x, Proj::Field(i as u32)), proj(&y, Proj::Field(i as u32)), t, false, span);
                }
            }
            TyKind::Array(el, n) => {
                if n > 0 {
                    let len = self.c_usize(n as u64);
                    self.cmp_elems(cx, x, y, el, len, span);
                }
            }
            TyKind::Slice(el) => self.cmp_slice(cx, x, y, el, span),
            TyKind::Adt(a, args) if top => self.cmp_adt(cx, x, y, a, &args, span),
            TyKind::Never => {}
            _ => self.cmp_call(cx, x, y, ty, span),
        }
    }

    /// Two `&str` operands, as byte slices.
    fn cmp_str(&mut self, cx: &Cx, a: Operand, b: Operand, span: Sp) {
        let p = self.s.p;
        let ab = self.rv_temp(Rvalue::Cast(CastKind::PtrToPtr, a, p.bytes_ref), p.bytes_ref, span);
        let bb = self.rv_temp(Rvalue::Cast(CastKind::PtrToPtr, b, p.bytes_ref), p.bytes_ref, span);
        self.cmp_slice(cx, proj(&Place::local(ab), Proj::Deref), proj(&Place::local(bb), Proj::Deref), p.u8_, span);
    }

    /// The common prefix element by element, then the lengths.
    fn cmp_slice(&mut self, cx: &Cx, x: Place, y: Place, el: TyId, span: Sp) {
        let p = self.s.p;
        let lx = self.rv_temp(Rvalue::Len(x.clone()), p.usize_, span);
        let ly = self.rv_temp(Rvalue::Len(y.clone()), p.usize_, span);
        let m = self.temp(p.usize_, span);
        let lt = self.rv_temp(Rvalue::BinOp(BinOp::Lt, Operand::Copy(Place::local(lx)), Operand::Copy(Place::local(ly))), p.bool_, span);
        let join = self.new_block();
        let other = self.when(lt, span);
        self.assign(Place::local(m), Rvalue::Use(Operand::Copy(Place::local(lx))), span);
        self.goto(join, span);
        self.cur = other;
        self.assign(Place::local(m), Rvalue::Use(Operand::Copy(Place::local(ly))), span);
        self.goto(join, span);
        self.cur = join;
        self.cmp_elems(cx, x, y, el, Operand::Copy(Place::local(m)), span);
        self.cmp_scalar(cx, Operand::Copy(Place::local(lx)), Operand::Copy(Place::local(ly)), false, span);
    }

    /// `x[i]` against `y[i]` for i in 0..len.
    fn cmp_elems(&mut self, cx: &Cx, x: Place, y: Place, el: TyId, len: Operand, span: Sp) {
        let p = self.s.p;
        let i = self.temp(p.usize_, span);
        self.assign(Place::local(i), Rvalue::Use(self.c_usize(0)), span);
        let head = self.new_block();
        self.goto(head, span);
        self.cur = head;
        let more = self.rv_temp(Rvalue::BinOp(BinOp::Lt, Operand::Copy(Place::local(i)), len), p.bool_, span);
        let out = self.when(more, span);
        self.cmp_inline(cx, proj(&x, Proj::Index(i)), proj(&y, Proj::Index(i)), el, false, span);
        self.assign(Place::local(i), Rvalue::BinOp(BinOp::Add, Operand::Copy(Place::local(i)), self.c_usize(1)), span);
        self.goto(head, span);
        self.cur = out;
    }

    /// A nested type's own `partial_cmp`/`cmp` (a user impl, or its
    /// `rs.pcmp.M`); unless it is `(Some(_))Equal`, that is the result.
    fn cmp_call(&mut self, cx: &Cx, x: Place, y: Place, ty: TyId, span: Sp) {
        let p = self.s.p;
        let (tr, targs) = if cx.partial { (self.s.pord_trait, alloc::vec![ty, ty]) } else { (self.s.ord_trait, alloc::vec![ty]) };
        let Some(tr) = tr else { return };
        let decl = self.s.traits[tr as usize].items[0].decl;
        let c = self.s.callee(decl, targs);
        let rt = self.ty(TyKind::Ref(Mutbl::Not, ty));
        let ra = self.rv_temp(Rvalue::Ref(BorrowKind::Shared, x), rt, span);
        let rb = self.rv_temp(Rvalue::Ref(BorrowKind::Shared, y), rt, span);
        let ret = ord_ty(self.s, cx.partial);
        let r = self.temp(ret, span);
        self.call_into(c, alloc::vec![Operand::Move(Place::local(ra)), Operand::Move(Place::local(rb))], Place::local(r), false, span);
        let mut ord = Place::local(r);
        if cx.partial {
            let (opt, some, _) = option_variants(self.s);
            let sd = self.s.tcx.adt(opt).variants[some as usize].discr;
            let d = self.rv_temp(Rvalue::Discriminant(Place::local(r)), p.isize_, span);
            let none = self.rv_temp(Rvalue::BinOp(BinOp::Ne, Operand::Move(Place::local(d)), self.c_int(p.isize_, sd as u64)), p.bool_, span);
            let next = self.when(none, span);
            self.assign(Place::local(RETURN_PLACE), Rvalue::Use(Operand::Copy(Place::local(r))), span);
            self.goto(cx.out, span);
            self.cur = next;
            ord = proj(&proj(&Place::local(r), Proj::Downcast(some)), Proj::Field(0));
        }
        // Equal's discriminant is 0
        let d = self.rv_temp(Rvalue::Discriminant(ord), p.isize_, span);
        let ne = self.rv_temp(Rvalue::BinOp(BinOp::Ne, Operand::Move(Place::local(d)), self.c_int(p.isize_, 0)), p.bool_, span);
        let next = self.when(ne, span);
        self.assign(Place::local(RETURN_PLACE), Rvalue::Use(Operand::Copy(Place::local(r))), span);
        self.goto(cx.out, span);
        self.cur = next;
    }

    /// A struct field by field; an enum by discriminant, then the fields
    /// of the variant both have.
    fn cmp_adt(&mut self, cx: &Cx, x: Place, y: Place, a: crate::ty::AdtId, args: &[TyId], span: Sp) {
        let p = self.s.p;
        let def = self.s.tcx.adt(a);
        let kind = def.kind;
        let shapes: Vec<(u64, usize)> = def.variants.iter().map(|v| (v.discr as u64, v.fields.len())).collect();
        if kind != AdtKind::Enum {
            let n = shapes.first().map(|s| s.1).unwrap_or(0);
            for i in 0..n as u32 {
                let ft = self.s.tcx.field_ty(a, args, 0, i);
                self.cmp_inline(cx, proj(&x, Proj::Field(i)), proj(&y, Proj::Field(i)), ft, false, span);
            }
            return;
        }
        if shapes.is_empty() {
            return;
        }
        let dx = self.rv_temp(Rvalue::Discriminant(x.clone()), p.isize_, span);
        let dy = self.rv_temp(Rvalue::Discriminant(y.clone()), p.isize_, span);
        self.cmp_scalar(cx, Operand::Copy(Place::local(dx)), Operand::Copy(Place::local(dy)), false, span);
        if shapes.iter().all(|s| s.1 == 0) {
            return;
        }
        let join = self.new_block();
        let mut targets = Vec::new();
        let mut arms = Vec::new();
        for (v, &(discr, n)) in shapes.iter().enumerate() {
            if n == 0 {
                continue;
            }
            let bb = self.new_block();
            targets.push((discr, bb));
            arms.push((v as u32, n, bb));
        }
        self.term(TermKind::SwitchInt { discr: Operand::Move(Place::local(dx)), targets, otherwise: join }, span);
        for (v, n, bb) in arms {
            self.cur = bb;
            let vx = proj(&x, Proj::Downcast(v));
            let vy = proj(&y, Proj::Downcast(v));
            for i in 0..n as u32 {
                let ft = self.s.tcx.field_ty(a, args, v, i);
                self.cmp_inline(cx, proj(&vx, Proj::Field(i)), proj(&vy, Proj::Field(i)), ft, false, span);
            }
            self.goto(join, span);
        }
        self.cur = join;
    }
}
