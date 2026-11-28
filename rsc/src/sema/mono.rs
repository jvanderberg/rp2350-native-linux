//! Instances of generic functions (docs/rsc-m5-sema.md, "Generics").
//!
//! A generic fn's body is checked, built and borrow-checked once, on its
//! generic IR, which then waits in the generic store. Every use of the fn
//! at concrete type arguments asks [`Sema::instance`] for a new `FnDef`
//! (`instance_of` set, params and ret substituted), queued until the
//! generic body is stored; [`Sema::instantiate_ready`] then copies that
//! body with the arguments substituted, resolving its `Callee::Generic`
//! calls to instances in turn. Instances go to the sink like any body,
//! which skips borrowck for them.

use alloc::vec::Vec;

use super::*;
use crate::ir::{AggKind, Body, Callee, Operand, Rvalue, StmtKind, TermKind};
use crate::ty::{FnDef, SigRegions};

/// How deep instances may request instances (rustc's recursion_limit is
/// 128; polymorphic recursion would go on forever).
pub const MAX_DEPTH: u32 = 64;

/// Whether `t` mentions a type parameter.
pub fn has_param(tcx: &Tcx, t: TyId) -> bool {
    match tcx.kind(t) {
        TyKind::Param(_) => true,
        TyKind::Tuple(xs) | TyKind::Adt(_, xs) | TyKind::FnDef(_, xs) => xs.iter().any(|&x| has_param(tcx, x)),
        TyKind::Ref(_, x) | TyKind::RawPtr(_, x) | TyKind::Array(x, _) | TyKind::Slice(x) => has_param(tcx, *x),
        TyKind::FnPtr(xs, r) => xs.iter().any(|&x| has_param(tcx, x)) || has_param(tcx, *r),
        _ => false,
    }
}

/// The number of region slots of `t` (the slot rule, ty::AdtRegions).
fn slot_count(tcx: &Tcx, t: TyId) -> u32 {
    match tcx.kind(t) {
        TyKind::Ref(_, x) => 1 + slot_count(tcx, *x),
        TyKind::RawPtr(_, x) | TyKind::Array(x, _) | TyKind::Slice(x) => slot_count(tcx, *x),
        TyKind::Tuple(xs) => xs.iter().map(|&x| slot_count(tcx, x)).sum(),
        TyKind::Adt(a, xs) => tcx.adt_regions(*a).map_or(0, |r| r.count) + xs.iter().map(|&x| slot_count(tcx, x)).sum::<u32>(),
        _ => 0,
    }
}

/// Walks generic type `g` in slot order, copying the generic signature's
/// lifetimes (`refs[*pos..]`) and giving the slots a `Param(n)` brings in
/// lifetimes of their own, shared by every occurrence of `Param(n)`.
struct RegionWalk<'a> {
    tcx: &'a Tcx,
    args: &'a [TyId],
    refs: &'a [u32],
    pos: usize,
    out: Vec<u32>,
    count: u32,
    /// The first lifetime of each Param's slots (0: not yet numbered).
    base: Vec<u32>,
}

impl RegionWalk<'_> {
    fn take(&mut self) -> bool {
        match self.refs.get(self.pos) {
            Some(&r) => {
                self.out.push(r);
                self.pos += 1;
                true
            }
            None => false,
        }
    }

    fn walk(&mut self, g: TyId) -> bool {
        match self.tcx.kind(g) {
            TyKind::Param(n) => {
                let n = *n as usize;
                let k = slot_count(self.tcx, self.args[n]);
                if k > 0 && self.base[n] == 0 {
                    self.base[n] = self.count + 1;
                    self.count += k;
                }
                for j in 0..k {
                    self.out.push(self.base[n] + j);
                }
                true
            }
            TyKind::Ref(_, x) => self.take() && self.walk(*x),
            TyKind::RawPtr(_, x) | TyKind::Array(x, _) | TyKind::Slice(x) => self.walk(*x),
            TyKind::Tuple(xs) => xs.clone().iter().all(|&x| self.walk(x)),
            TyKind::Adt(a, xs) => {
                let n = self.tcx.adt_regions(*a).map_or(0, |r| r.count);
                let xs = xs.clone();
                (0..n).all(|_| self.take()) && xs.iter().all(|&x| self.walk(x))
            }
            _ => true,
        }
    }
}

/// The lifetimes of an instance's signature: the generic one's, plus a
/// lifetime per region slot of each type argument (shared between the
/// Param's uses, as one type `T` has one set of regions). None if the
/// generic signature has none (or doesn't match its types).
fn instance_regions(tcx: &Tcx, f: FnId, args: &[TyId]) -> Option<SigRegions> {
    let fd = tcx.func(f);
    let r = fd.regions.as_ref()?;
    let mut w = RegionWalk { tcx, args, refs: &r.refs, pos: 0, out: Vec::new(), count: r.count, base: alloc::vec![0; args.len()] };
    let tys: Vec<TyId> = fd.params.iter().copied().chain(core::iter::once(fd.ret)).collect();
    for t in tys {
        if !w.walk(t) {
            return None;
        }
    }
    if w.pos != r.refs.len() {
        return None;
    }
    Some(SigRegions { count: w.count, refs: w.out, bounds: r.bounds.clone(), elided: r.elided.clone() })
}

impl Sema {
    /// The instance of generic fn `f` at concrete `args` (made and queued
    /// the first time it is asked for).
    pub fn instance(&mut self, f: FnId, args: Vec<TyId>) -> FnId {
        if let Some(&i) = self.instances.get(&(f, args.clone())) {
            return i;
        }
        let fd = self.tcx.func(f);
        let (name, span, file, kind, diverges) = (fd.name, fd.span, fd.file, fd.kind, fd.diverges);
        let (params, ret) = (fd.params.clone(), fd.ret);
        let base = cat(&[&fd.symbol, ".inst"]);
        let symbol = self.unique_symbol(&base);
        let params: Vec<TyId> = params.iter().map(|&p| self.tcx.subst(p, &args)).collect();
        let ret = self.tcx.subst(ret, &args);
        let regions = instance_regions(&self.tcx, f, &args);
        self.tcx.fns.push(FnDef {
            name,
            symbol,
            kind,
            params,
            ret,
            diverges,
            regions,
            span,
            file,
            generics: 0,
            copy_params: 0,
            instance_of: Some((f, args.clone())),
        });
        let gi = &self.fninfo[f.0 as usize];
        let info = FnInfo {
            src: FnSrc::Instance,
            body: None,
            file: gi.file,
            scope: gi.scope,
            params: gi.params.clone(),
            self_ty: gi.self_ty.map(|t| self.tcx.subst(t, &args)),
            lts: None,
            parent_generics: 0,
        };
        self.fninfo.push(info);
        let i = FnId(self.tcx.fns.len() as u32 - 1);
        self.instances.insert((f, args), i);
        let depth = self.inst_depth + 1;
        if depth > MAX_DEPTH {
            if !self.inst_overflow {
                self.inst_overflow = true;
                let m = cat(&["reached the recursion limit while instantiating `", &self.tcx.func(f).symbol.clone(), "`"]);
                self.error(file, span, None, m);
            }
        } else {
            self.inst_queue.push((i, depth));
        }
        i
    }

    /// The callee of a call of `f` at `args`: an instance if they are
    /// concrete, else (in a generic body) `Callee::Generic`.
    pub fn callee(&mut self, f: FnId, args: Vec<TyId>) -> Callee {
        if args.is_empty() {
            Callee::Fn(f)
        } else if args.iter().any(|&t| has_param(&self.tcx, t)) {
            Callee::Generic(f, args)
        } else {
            Callee::Fn(self.instance(f, args))
        }
    }

    /// Builds the queued instances whose generic bodies are stored, and
    /// those they ask for, handing each to `sink`.
    pub fn instantiate_ready(&mut self, sink: &mut dyn BodySink) {
        let mut i = 0;
        while i < self.inst_queue.len() && self.errors == 0 {
            let (f, depth) = self.inst_queue[i];
            let Some((g, args)) = self.tcx.func(f).instance_of.clone() else {
                i += 1;
                continue;
            };
            if !self.generic_store.contains_key(&g) {
                i += 1;
                continue;
            }
            self.inst_queue.swap_remove(i);
            self.inst_depth = depth;
            let body = self.instantiate(g, f, &args);
            self.inst_depth = 0;
            self.instances_built += 1;
            self.push_body(body);
            self.flush(sink);
            i = 0;
        }
    }

    /// A copy of generic `g`'s stored body for instance `f` at `args`.
    fn instantiate(&mut self, g: FnId, f: FnId, args: &[TyId]) -> Body {
        let gb = &self.generic_store[&g];
        let mut b = gb.clone();
        b.func = f;
        let tcx = &mut self.tcx;
        for l in b.locals.iter_mut() {
            l.ty = tcx.subst(l.ty, args);
        }
        let mut calls: Vec<(usize, FnId, Vec<TyId>)> = Vec::new();
        for (bi, bl) in b.blocks.iter_mut().enumerate() {
            bl.stmts.retain(|s| !matches!(s.kind, StmtKind::Ascribe(..)));
            for s in bl.stmts.iter_mut() {
                if let StmtKind::Assign(_, rv) = &mut s.kind {
                    subst_rvalue(tcx, rv, args);
                }
            }
            match &mut bl.term.kind {
                TermKind::SwitchInt { discr, .. } => subst_op(tcx, discr, args),
                TermKind::Call { func, args: ops, .. } => {
                    for o in ops.iter_mut() {
                        subst_op(tcx, o, args);
                    }
                    match func {
                        Callee::Ptr(o) => subst_op(tcx, o, args),
                        Callee::Generic(h, targs) => {
                            let targs: Vec<TyId> = targs.iter().map(|&t| tcx.subst(t, args)).collect();
                            calls.push((bi, *h, targs));
                        }
                        Callee::Fn(_) => {}
                    }
                }
                TermKind::Assert { cond, msg, .. } => {
                    subst_op(tcx, cond, args);
                    if let crate::ir::AssertKind::Bounds { len, index } = msg {
                        subst_op(tcx, len, args);
                        subst_op(tcx, index, args);
                    }
                }
                _ => {}
            }
        }
        for (bi, h, targs) in calls {
            let c = self.callee(h, targs);
            if let TermKind::Call { func, .. } = &mut b.blocks[bi].term.kind {
                *func = c;
            }
        }
        b
    }
}

fn subst_op(tcx: &mut Tcx, o: &mut Operand, args: &[TyId]) {
    if let Operand::Const(c) = o {
        c.ty = tcx.subst(c.ty, args);
    }
}

fn subst_rvalue(tcx: &mut Tcx, rv: &mut Rvalue, args: &[TyId]) {
    match rv {
        Rvalue::Use(o) | Rvalue::Repeat(o, _) | Rvalue::UnOp(_, o) => subst_op(tcx, o, args),
        Rvalue::BinOp(_, a, b) | Rvalue::CheckedBinOp(_, a, b) | Rvalue::Subslice(_, _, a, b) => {
            subst_op(tcx, a, args);
            subst_op(tcx, b, args);
        }
        Rvalue::Cast(_, o, t) => {
            subst_op(tcx, o, args);
            *t = tcx.subst(*t, args);
        }
        Rvalue::Aggregate(k, ops) => {
            match k {
                AggKind::Array(t) => *t = tcx.subst(*t, args),
                AggKind::Adt(_, _, ts) => {
                    for t in ts.iter_mut() {
                        *t = tcx.subst(*t, args);
                    }
                }
                AggKind::Tuple => {}
            }
            for o in ops.iter_mut() {
                subst_op(tcx, o, args);
            }
        }
        Rvalue::Ref(..) | Rvalue::Discriminant(_) | Rvalue::Len(_) => {}
    }
}

/// About the heap a body takes (its Vecs' capacities, places' projections
/// and call arguments included): for measuring the generic store.
pub fn body_bytes(b: &Body) -> usize {
    use core::mem::size_of;
    use crate::ir::{Block, LocalDecl, Place, Stmt};
    fn place(p: &Place) -> usize {
        p.proj.capacity() * size_of::<crate::ir::Proj>()
    }
    fn op(o: &Operand) -> usize {
        match o {
            Operand::Copy(p) | Operand::Move(p) => place(p),
            Operand::Const(_) => 0,
        }
    }
    let mut n = b.locals.capacity() * size_of::<LocalDecl>() + b.blocks.capacity() * size_of::<Block>();
    for bl in &b.blocks {
        n += bl.stmts.capacity() * size_of::<Stmt>();
        for s in &bl.stmts {
            if let StmtKind::Assign(p, rv) = &s.kind {
                n += place(p);
                match rv {
                    Rvalue::Ref(_, q) | Rvalue::Discriminant(q) | Rvalue::Len(q) => n += place(q),
                    Rvalue::Aggregate(_, ops) => n += ops.capacity() * size_of::<Operand>() + ops.iter().map(op).sum::<usize>(),
                    Rvalue::Use(o) | Rvalue::Repeat(o, _) | Rvalue::UnOp(_, o) | Rvalue::Cast(_, o, _) => n += op(o),
                    Rvalue::BinOp(_, a, c) | Rvalue::CheckedBinOp(_, a, c) => n += op(a) + op(c),
                    Rvalue::Subslice(_, q, a, c) => n += place(q) + op(a) + op(c),
                }
            }
        }
        if let TermKind::Call { args, dest, .. } = &bl.term.kind {
            n += args.capacity() * size_of::<Operand>() + args.iter().map(op).sum::<usize>() + place(dest);
        }
    }
    n
}
