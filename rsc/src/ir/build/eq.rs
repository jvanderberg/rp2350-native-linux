//! `==` and `!=` on compound types: tuples, arrays, slices and ADTs with
//! `#[derive(PartialEq)]` (Option and Result among them). Each such type
//! gets a synthesized `rs.eq.N(a: &T, b: &T) -> bool` (N the type's id),
//! as `PartialEq::eq` takes its operands by reference. Inside, scalars
//! compare with `Ne`, `&str` with `rs.str_eq`, nested ADTs call their own
//! `rs.eq.M`, and tuples, arrays and references are compared inline.

use alloc::vec::Vec;

use super::fmt::new_synth;
use super::*;
use crate::sema::FnSrc;

/// The generated `PartialEq::eq` of `ty`: `fn(&T, &T) -> bool`.
pub fn eq_fn(s: &mut Sema, ty: TyId) -> FnId {
    if let Some(f) = super::fmt::cached(s, FnSrc::Eq(ty)) {
        return f;
    }
    let p = s.p;
    let r = s.tcx.intern(TyKind::Ref(Mutbl::Not, ty));
    let name = cat(&["rs.eq.", &crate::sema::num(ty.0 as u64)]);
    let f = new_synth(s, &name, alloc::vec![r, r], p.bool_, FnSrc::Eq(ty));
    f
}

pub fn build_eq(s: &mut Sema, ast: &Ast, t: &Tables, f: FnId, ty: TyId) -> Body {
    let p = s.p;
    let sp = Sp::default();
    let r = s.tcx.intern(TyKind::Ref(Mutbl::Not, ty));
    let mut b = B::new(s, ast, t, f, FileId(0), sp, p.bool_);
    let a = b.new_local(r, LocalKind::Arg, false, None, sp);
    let c = b.new_local(r, LocalKind::Arg, false, None, sp);
    b.body.arg_count = 2;
    b.push_scope();
    let no = b.new_block();
    let x = proj(&Place::local(a), Proj::Deref);
    let y = proj(&Place::local(c), Proj::Deref);
    b.eq_inline(x, y, ty, no, true, false, sp);
    let done = b.new_block();
    b.assign(Place::local(RETURN_PLACE), Rvalue::Use(b.c_bool(true)), sp);
    b.goto(done, sp);
    b.cur = no;
    b.assign(Place::local(RETURN_PLACE), Rvalue::Use(b.c_bool(false)), sp);
    b.goto(done, sp);
    b.cur = done;
    b.pop_scope(sp);
    b.term(TermKind::Return, sp);
    b.finish()
}

impl<'a> B<'a> {
    /// `x == y` (both of type `ty`): `PartialEq::eq`, a user impl's or
    /// the compiler-known `rs.eq.N`; `ne`: `x != y` by `PartialEq::ne`.
    pub fn eq_call(&mut self, x: Place, y: Place, ty: TyId, ne: bool, span: Sp) -> Local {
        let c = match self.s.peq_trait {
            Some(tr) => {
                let decl = self.s.traits[tr as usize].items[ne as usize].decl;
                self.s.callee(decl, alloc::vec![ty, ty])
            }
            None => Callee::Fn(eq_fn(self.s, ty)),
        };
        let rt = self.ty(TyKind::Ref(Mutbl::Not, ty));
        let ra = self.rv_temp(Rvalue::Ref(BorrowKind::Shared, x), rt, span);
        let rb = self.rv_temp(Rvalue::Ref(BorrowKind::Shared, y), rt, span);
        let r = self.temp(self.s.p.bool_, span);
        self.call_into(c, alloc::vec![Operand::Move(Place::local(ra)), Operand::Move(Place::local(rb))], Place::local(r), false, span);
        r
    }

    /// Goes to `no` unless `flag` is true.
    fn unless(&mut self, flag: Local, no: Bb, span: Sp) {
        let next = self.new_block();
        self.term(TermKind::SwitchInt { discr: Operand::Move(Place::local(flag)), targets: alloc::vec![(0, no)], otherwise: next }, span);
        self.cur = next;
    }

    /// Goes to `no` if `flag` is true.
    fn if_set(&mut self, flag: Local, no: Bb, span: Sp) {
        let next = self.new_block();
        self.term(TermKind::SwitchInt { discr: Operand::Move(Place::local(flag)), targets: alloc::vec![(0, next)], otherwise: no }, span);
        self.cur = next;
    }

    /// Compares the places `x` and `y` of type `ty`, going to `no` if they
    /// differ and on in the current block if equal. `top`: the ADT itself
    /// is compared here (not by a call to its own `rs.eq.N`). `ne`: they
    /// differ by `!=`, as rustc's std has it (bug 18): an array's or a
    /// slice's elements by their `ne` (`!any(x != y)`, for `==` and `!=`
    /// both), a tuple's fields and a reference's target as the tuple or
    /// reference is, an ADT by its `PartialEq::ne` (a user impl's may
    /// disagree with its `eq`; a derived or std one's is `!eq`).
    ///
    /// Known divergence: a tuple's own `!=` (and a `&T`'s, a generic `T`'s
    /// at a tuple or reference) is `!rs.eq.N`, so a user `ne` inside it is
    /// not called; rustc's is the fields' `ne`. It needs a second
    /// synthesized fn (`rs.ne.N`), +452 B of board text: kept on the local
    /// branch rsc/sema-tuple-ne (b9640b8), left out (2026-11-29).
    fn eq_inline(&mut self, x: Place, y: Place, ty: TyId, no: Bb, top: bool, ne: bool, span: Sp) {
        let p = self.s.p;
        match self.s.tcx.kind(ty).clone() {
            TyKind::Int(_) | TyKind::Float(_) | TyKind::Bool | TyKind::Char | TyKind::RawPtr(..) | TyKind::FnPtr(..) => {
                let d = self.rv_temp(Rvalue::BinOp(BinOp::Ne, Operand::Copy(x), Operand::Copy(y)), p.bool_, span);
                self.if_set(d, no, span);
            }
            TyKind::Ref(_, inner) => {
                if *self.s.tcx.kind(inner) == TyKind::Str {
                    let f = self.str_eq_fn();
                    let r = self.call(f, alloc::vec![Operand::Copy(x), Operand::Copy(y)], span);
                    self.unless(r, no, span);
                } else {
                    self.eq_inline(proj(&x, Proj::Deref), proj(&y, Proj::Deref), inner, no, false, ne, span);
                }
            }
            TyKind::Str => {
                let sr = p.str_ref;
                let ra = self.rv_temp(Rvalue::Ref(BorrowKind::Shared, x), sr, span);
                let rb = self.rv_temp(Rvalue::Ref(BorrowKind::Shared, y), sr, span);
                let f = self.str_eq_fn();
                let r = self.call(f, alloc::vec![Operand::Move(Place::local(ra)), Operand::Move(Place::local(rb))], span);
                self.unless(r, no, span);
            }
            TyKind::Tuple(ts) => {
                for (i, &t) in ts.iter().enumerate() {
                    self.eq_inline(proj(&x, Proj::Field(i as u32)), proj(&y, Proj::Field(i as u32)), t, no, false, ne, span);
                }
            }
            TyKind::Array(el, n) => {
                if n > 0 {
                    let len = self.c_usize(n as u64);
                    self.eq_elems(x, y, el, len, no, span);
                }
            }
            TyKind::Slice(el) => {
                let lx = self.rv_temp(Rvalue::Len(x.clone()), p.usize_, span);
                let ly = self.rv_temp(Rvalue::Len(y.clone()), p.usize_, span);
                let d = self.rv_temp(Rvalue::BinOp(BinOp::Ne, Operand::Copy(Place::local(lx)), Operand::Copy(Place::local(ly))), p.bool_, span);
                self.if_set(d, no, span);
                self.eq_elems(x, y, el, Operand::Copy(Place::local(lx)), no, span);
            }
            TyKind::Adt(a, args) if top => self.eq_adt(x, y, a, &args, no, span),
            TyKind::Adt(..) => {
                let r = self.eq_call(x, y, ty, ne, span);
                if ne { self.if_set(r, no, span) } else { self.unless(r, no, span) }
            }
            _ => {}
        }
    }

    /// `x[i] == y[i]` for i in 0..len.
    fn eq_elems(&mut self, x: Place, y: Place, el: TyId, len: Operand, no: Bb, span: Sp) {
        let p = self.s.p;
        let i = self.temp(p.usize_, span);
        self.assign(Place::local(i), Rvalue::Use(self.c_usize(0)), span);
        let head = self.new_block();
        self.goto(head, span);
        self.cur = head;
        let more = self.rv_temp(Rvalue::BinOp(BinOp::Lt, Operand::Copy(Place::local(i)), len), p.bool_, span);
        let body = self.new_block();
        let out = self.new_block();
        self.term(TermKind::SwitchInt { discr: Operand::Move(Place::local(more)), targets: alloc::vec![(0, out)], otherwise: body }, span);
        self.cur = body;
        self.eq_inline(proj(&x, Proj::Index(i)), proj(&y, Proj::Index(i)), el, no, false, true, span);
        self.assign(Place::local(i), Rvalue::BinOp(BinOp::Add, Operand::Copy(Place::local(i)), self.c_usize(1)), span);
        self.goto(head, span);
        self.cur = out;
    }

    /// A struct field by field; an enum by discriminant, then the fields of
    /// the variant both have.
    fn eq_adt(&mut self, x: Place, y: Place, a: crate::ty::AdtId, args: &[TyId], no: Bb, span: Sp) {
        let p = self.s.p;
        let def = self.s.tcx.adt(a);
        let kind = def.kind;
        let shapes: Vec<(u64, usize)> = def.variants.iter().map(|v| (v.discr as u64, v.fields.len())).collect();
        if kind != AdtKind::Enum {
            let n = shapes.first().map(|s| s.1).unwrap_or(0);
            for i in 0..n as u32 {
                let ft = self.s.tcx.field_ty(a, args, 0, i);
                self.eq_inline(proj(&x, Proj::Field(i)), proj(&y, Proj::Field(i)), ft, no, false, false, span);
            }
            return;
        }
        if shapes.is_empty() {
            return;
        }
        let dx = self.rv_temp(Rvalue::Discriminant(x.clone()), p.isize_, span);
        let dy = self.rv_temp(Rvalue::Discriminant(y.clone()), p.isize_, span);
        let d = self.rv_temp(Rvalue::BinOp(BinOp::Ne, Operand::Copy(Place::local(dx)), Operand::Copy(Place::local(dy))), p.bool_, span);
        self.if_set(d, no, span);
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
                self.eq_inline(proj(&vx, Proj::Field(i)), proj(&vy, Proj::Field(i)), ft, no, false, false, span);
            }
            self.goto(join, span);
        }
        self.cur = join;
    }
}
