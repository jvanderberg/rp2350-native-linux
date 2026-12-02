//! `std::intrinsics` (rsc/std/README.md, agreed with H): each call is
//! lowered in place.

use alloc::vec::Vec;

use super::*;
use crate::sema::rt::RtFn;
use crate::sema::stdsrc::Intr;

impl B<'_> {
    /// `dest = k::<targs>(args)`.
    pub(super) fn intrinsic(&mut self, dest: Place, k: Intr, args: &[ExprId], targs: &[TyId], span: Sp) {
        let p = self.s.p;
        let ops: Vec<Operand> = args.iter().map(|&a| self.operand(a)).collect();
        let arg_ty = |b: &mut Self, i: usize| {
            let a = args[i];
            let t = b.ety(a);
            b.adjusted_ty(a, t)
        };
        let dest_ty = self.place_ty(&dest);
        let mut ops = ops.into_iter();
        let mut next = || ops.next().expect("intrinsic arity");
        match k {
            Intr::SizeOf | Intr::AlignOf | Intr::IsCopy | Intr::NeedsDrop => {
                let n = match k {
                    Intr::SizeOf => NullOp::SizeOf,
                    Intr::AlignOf => NullOp::AlignOf,
                    Intr::IsCopy => NullOp::IsCopy,
                    _ => NullOp::NeedsDrop,
                };
                self.assign(dest, Rvalue::NullaryOp(n, targs[0]), span);
            }
            Intr::AlignOfVal => {
                let _ = next();
                self.assign(dest, Rvalue::NullaryOp(NullOp::AlignOf, targs[0]), span);
            }
            Intr::SizeOfVal => {
                let vt = arg_ty(self, 0);
                let v = next();
                self.size_of_val(dest, targs[0], v, vt, span);
            }
            Intr::Forget => {
                // moved into a local no scope drops
                let t = arg_ty(self, 0);
                let l = self.new_local(t, LocalKind::Temp, false, None, span);
                self.assign(Place::local(l), Rvalue::Use(next()), span);
                self.assign(dest, Rvalue::Use(self.c_unit()), span);
            }
            Intr::PtrRead => {
                // a bitwise copy out of `*p` (the source is not dropped)
                let pt = arg_ty(self, 0);
                let pl = self.to_temp(next(), pt, span);
                self.assign(dest, Rvalue::Use(Operand::Copy(proj(&Place::local(pl), Proj::Deref))), span);
            }
            Intr::PtrWrite => {
                // a store, with no drop of what was there
                let pt = arg_ty(self, 0);
                let pl = self.to_temp(next(), pt, span);
                let v = next();
                self.assign(proj(&Place::local(pl), Proj::Deref), Rvalue::Use(v), span);
                self.assign(dest, Rvalue::Use(self.c_unit()), span);
            }
            Intr::PtrAdd => {
                let (a, n) = (next(), next());
                self.assign(dest, Rvalue::BinOp(BinOp::Offset, a, n), span);
            }
            Intr::SliceFromRawParts | Intr::SliceFromRawPartsMut => {
                let (a, n) = (next(), next());
                self.assign(dest, Rvalue::Aggregate(AggKind::FatPtr(dest_ty), alloc::vec![a, n]), span);
            }
            Intr::StrFromUtf8Unchecked => {
                let a = next();
                self.assign(dest, Rvalue::Cast(CastKind::PtrToPtr, a, dest_ty), span);
            }
            Intr::CharFromU32Unchecked => {
                let a = next();
                self.assign(dest, Rvalue::Cast(CastKind::IntToInt, a, p.char_), span);
            }
            Intr::Alloc | Intr::Realloc | Intr::Dealloc => {
                let f = match k {
                    Intr::Alloc => RtFn::Alloc,
                    Intr::Realloc => RtFn::Realloc,
                    _ => RtFn::Dealloc,
                };
                let id = self.s.rt_fn(f);
                let all: Vec<Operand> = core::iter::from_fn(|| Some(next())).take(args.len()).collect();
                self.call_into(Callee::Fn(id), all, dest, false, span);
            }
            Intr::PanicStr | Intr::PanicBounds | Intr::PanicUnwrapNone => {
                let mut all: Vec<Operand> = core::iter::from_fn(|| Some(next())).take(args.len()).collect();
                all.push(self.loc(span));
                let f = match k {
                    Intr::PanicStr => RtFn::PanicStr,
                    Intr::PanicBounds => RtFn::PanicBounds,
                    _ => RtFn::PanicUnwrapNone,
                };
                let id = self.s.rt_fn(f);
                self.call_into(Callee::Fn(id), all, dest, true, span);
            }
            Intr::PanicUnwrapErr | Intr::PanicUnwrapErrOk | Intr::PanicExpectErr => {
                // (msg,) &value as a pointer, the value's Debug rs_fmt_fn, loc
                let mut all = Vec::new();
                if k == Intr::PanicExpectErr {
                    all.push(next());
                }
                let r = next();
                let rt_ = arg_ty(self, args.len() - 1);
                let rl = self.to_temp(r, rt_, span);
                let vp = self.rv_temp(Rvalue::Cast(CastKind::PtrToPtr, Operand::Copy(Place::local(rl)), p.ptr_c), p.ptr_c, span);
                all.push(Operand::Move(Place::local(vp)));
                let vt = targs[0];
                let ff = self.s.fmt_fn_ty();
                let kind = if crate::sema::mono::has_param(&self.s.tcx, vt) {
                    let m = self.s.fmt_marker(true);
                    ConstKind::GenericFnAddr(m, alloc::vec![vt])
                } else {
                    ConstKind::FnAddr(super::debug_fn(self.s, vt))
                };
                all.push(Operand::Const(Const { ty: ff, kind }));
                all.push(self.loc(span));
                let f = match k {
                    Intr::PanicUnwrapErr => RtFn::PanicUnwrapErr,
                    Intr::PanicUnwrapErrOk => RtFn::PanicUnwrapErrOk,
                    _ => RtFn::PanicExpectErr,
                };
                let id = self.s.rt_fn(f);
                self.call_into(Callee::Fn(id), all, dest, true, span);
            }
            // contract 3.5.2: a call of the runtime function of its name
            _ => {
                let params: Vec<TyId> = (0..args.len()).map(|i| arg_ty(self, i)).collect();
                let id = self.s.rt_sys(k, params, dest_ty);
                let all: Vec<Operand> = core::iter::from_fn(|| Some(next())).take(args.len()).collect();
                self.call_into(Callee::Fn(id), all, dest, false, span);
            }
        }
    }
}

impl B<'_> {
    /// G237: `dest = size_of_val::<t>(v)`: a Sized T's size_of; an unsized
    /// one's prefix and its length's elements, rounded up to its alignment.
    /// A generic T branches on IsSized (mono keeps one side).
    #[inline(never)]
    fn size_of_val(&mut self, dest: Place, t: TyId, v: Operand, vt: TyId, span: Sp) {
        let p = self.s.p;
        let u = p.usize_;
        let mut join = None;
        if crate::sema::mono::has_param(&self.s.tcx, t) {
            let c = self.rv_temp(Rvalue::NullaryOp(NullOp::IsSized, t), p.bool_, span);
            let (sz, un, j) = (self.new_block(), self.new_block(), self.new_block());
            self.term(TermKind::SwitchInt { discr: Operand::Move(Place::local(c)), targets: alloc::vec![(0, un)], otherwise: sz }, span);
            self.cur = sz;
            self.assign(dest.clone(), Rvalue::NullaryOp(NullOp::SizeOf, t), span);
            self.goto(j, span);
            self.cur = un;
            join = Some(j);
        } else if self.s.tcx.unsized_tail(t).is_none() {
            return self.assign(dest, Rvalue::NullaryOp(NullOp::SizeOf, t), span);
        }
        // ls: len, elem size, prefix, align, 1; then by the table: len *
        // elem, + prefix (s), align - 1 (a1), s + a1 (t), t & a1; t - that
        let vl = self.to_temp(v, vt, span);
        let mut ls = alloc::vec![self.rv_temp(Rvalue::Len(proj(&Place::local(vl), Proj::Deref)), u, span)];
        for k in [NullOp::ElemSize, NullOp::SizeOf, NullOp::AlignOf] {
            ls.push(self.rv_temp(Rvalue::NullaryOp(k, t), u, span));
        }
        ls.push(self.rv_temp(Rvalue::Use(self.c_usize(1)), u, span));
        for (op, x, y) in [(BinOp::Mul, 0, 1), (BinOp::Add, 2, 5), (BinOp::Sub, 3, 4), (BinOp::Add, 6, 7), (BinOp::BitAnd, 8, 7), (BinOp::Sub, 8, 9)] {
            let rv = Rvalue::BinOp(op, Operand::Copy(Place::local(ls[x])), Operand::Copy(Place::local(ls[y])));
            ls.push(self.rv_temp(rv, u, span));
        }
        self.assign(dest, Rvalue::Use(Operand::Move(Place::local(ls[10]))), span);
        if let Some(j) = join {
            self.goto(j, span);
            self.cur = j;
        }
    }

    /// `vec![a, b]` (`vec![x; n]`, x Copy): `Vec::with_capacity(n)`, then
    /// a push of each element, as rustc's exact capacity.
    pub(super) fn vec_macro(&mut self, dest: Place, e: ExprId, args: crate::syntax::ast::MacArgs, span: Sp) {
        use crate::syntax::ast::MacArgs;
        let p = self.s.p;
        let vt = self.ety(e);
        let TyKind::Adt(va, targs) = self.s.tcx.kind(vt).clone() else { return };
        let method = |b: &Self, n: &[u8]| {
            b.s.methods.iter().find(|m| m.adt == va && b.s.sy.get(m.name) == n).and_then(|m| match m.def {
                crate::sema::Def::Fn(f) => Some(f),
                _ => None,
            })
        };
        let (Some(wc), Some(push)) = (method(self, b"with_capacity"), method(self, b"push")) else {
            self.s.unsupported(self.file, span, "`vec!` (std-lite's Vec has no with_capacity/push)");
            return;
        };
        let el = targs[0];
        let (elems, rep): (Vec<ExprId>, Option<(ExprId, ExprId)>) = match args {
            MacArgs::Exprs(l) => (self.ast.list(l).to_vec(), None),
            MacArgs::Repeat(x, n) => (Vec::new(), Some((x, n))),
            _ => return,
        };
        // the repeated value and the count, first (as rustc's from_elem)
        let rep = rep.map(|(x, n)| {
            let xo = self.operand(x);
            let xl = self.to_temp(xo, el, span);
            let no = self.operand(n);
            (xl, self.to_temp(no, p.usize_, span))
        });
        let cap = match rep {
            Some((_, nl)) => Operand::Copy(Place::local(nl)),
            None => self.c_usize(elems.len() as u64),
        };
        let v = self.temp(vt, span);
        let c = self.s.callee(wc, targs.clone());
        self.call_into(c, alloc::vec![cap], Place::local(v), false, span);
        let rt = self.ty(TyKind::Ref(Mutbl::Mut, vt));
        let push_one = |b: &mut Self, val: Operand| {
            let r = b.rv_temp(Rvalue::Ref(BorrowKind::TwoPhaseMut, Place::local(v)), rt, span);
            let u = b.temp(p.unit, span);
            let c = b.s.callee(push, targs.clone());
            b.call_into(c, alloc::vec![Operand::Move(Place::local(r)), val], Place::local(u), false, span);
        };
        for x in elems {
            let o = self.operand(x);
            push_one(self, o);
        }
        let cp = self.s.tcx.func(self.body.func).copy_params;
        let copy = self.s.tcx.is_copy_in(el, cp);
        if let Some((xl, nl)) = rep {
            // Copy: for _ in 0..n { v.push(x) }. Else as std's from_elem:
            // for _ in 1..n { v.push(x.clone()) }, then x itself (dropped
            // if n is 0)
            let i = self.temp(p.usize_, span);
            let start = if copy { 0 } else { 1 };
            self.assign(Place::local(i), Rvalue::Use(self.c_usize(start)), span);
            let head = self.new_block();
            let body = self.new_block();
            let exit = self.new_block();
            self.goto(head, span);
            self.cur = head;
            let lt = self.rv_temp(Rvalue::BinOp(BinOp::Lt, Operand::Copy(Place::local(i)), Operand::Copy(Place::local(nl))), p.bool_, span);
            self.term(TermKind::SwitchInt { discr: Operand::Move(Place::local(lt)), targets: alloc::vec![(0, exit)], otherwise: body }, span);
            self.cur = body;
            let val = if copy { Operand::Copy(Place::local(xl)) } else { self.clone_of(Place::local(xl), el, span) };
            push_one(self, val);
            let one = self.c_usize(1);
            self.assign(Place::local(i), Rvalue::BinOp(BinOp::Add, Operand::Copy(Place::local(i)), one), span);
            self.goto(head, span);
            self.cur = exit;
            if !copy {
                // if n > 0 { v.push(x) } else { drop(x) }
                let pos = self.rv_temp(Rvalue::BinOp(BinOp::Gt, Operand::Copy(Place::local(nl)), self.c_usize(0)), p.bool_, span);
                let (yes, no, join) = (self.new_block(), self.new_block(), self.new_block());
                self.term(TermKind::SwitchInt { discr: Operand::Move(Place::local(pos)), targets: alloc::vec![(0, no)], otherwise: yes }, span);
                self.cur = yes;
                push_one(self, Operand::Move(Place::local(xl)));
                self.goto(join, span);
                self.cur = no;
                self.drop_place(Place::local(xl), span);
                self.goto(join, span);
                self.cur = join;
            }
        }
        self.assign(dest, Rvalue::Use(Operand::Move(Place::local(v))), span);
    }
}
