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
use crate::ir::{AggKind, Body, Callee, Const, ConstKind, Local, Operand, Place, Rvalue, StmtKind, TermKind};
use crate::ty::FnDef;

/// How deep instances may request instances (polymorphic recursion would
/// go on forever). G183: rustc's recursion_limit, 128: it counts an item's
/// recurrences, this the chain, but a chain of 64 distinct generic fns (or
/// 31 iterator adapters, two links each) is real. Mono is a queue: no stack.
pub const MAX_DEPTH: u32 = 128;

/// Whether `t` mentions a type parameter.
pub fn has_param(tcx: &Tcx, t: TyId) -> bool {
    super::traits::any_param(tcx, t, &|_| true)
}

impl Sema {
    /// The instance of generic fn `f` at concrete `args` (made and queued
    /// the first time it is asked for).
    pub fn instance(&mut self, f: FnId, args: Vec<TyId>) -> FnId {
        if let Ok(k) = self.instances.binary_search_by(|x| (x.0, &x.1).cmp(&(f, &args))) {
            return self.instances[k].2;
        }
        let fd = self.tcx.func(f);
        let (name, span, file, kind, diverges) = (fd.name, fd.span, fd.file, fd.kind, fd.diverges);
        let (params, ret) = (fd.params.clone(), fd.ret);
        // the generic's lifetimes: borrowck substitutes them itself, from
        // `instance_of`
        let regions = fd.regions.clone();
        let base = cat(&[&fd.symbol, ".inst"]);
        let symbol = self.unique_symbol(&base);
        let params: Vec<TyId> = params.iter().map(|&p| self.tcx.subst(p, &args)).collect();
        let ret = self.tcx.subst(ret, &args);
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
            bounds: Vec::new(),
        };
        self.fninfo.push(info);
        let i = FnId(self.tcx.fns.len() as u32 - 1);
        let at = self.instances.binary_search_by(|x| (x.0, &x.1).cmp(&(f, &args))).unwrap_or_else(|k| k);
        self.instances.insert(at, (f, args, i));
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
    /// concrete, else (in a generic body) `Callee::Generic`. A trait
    /// method declaration goes to the selected impl's method (or its
    /// default body), or stays `Callee::Trait`; a formatting marker goes to
    /// the type's `rs_fmt_fn`.
    /// Whether `f` at `args` is `Clone::clone` of a concrete Copy type.
    pub fn is_copy_clone(&self, f: FnId, args: &[TyId]) -> bool {
        let Some(tr) = self.clone_trait else { return false };
        self.traits[tr as usize].items.first().is_some_and(|it| it.decl == f) && args.len() == 1 && !has_param(&self.tcx, args[0]) && self.tcx.is_copy_in(args[0], 0)
    }

    pub fn callee(&mut self, f: FnId, args: Vec<TyId>) -> Callee {
        if args.is_empty() {
            return Callee::Fn(f);
        }
        // a dyn's method: its vtable slot (3.4.6)
        let ti = match self.fninfo[f.0 as usize].src {
            FnSrc::FnCall(k, _) => self.fn_traits.map(|t| (t + [2, 1, 0][k as usize & 3], u32::MAX)),
            _ => self.trait_decls.get(&f).copied(),
        };
        // (another trait's, a blanket impl's at the dyn: as for any type)
        if let (TyKind::Dyn(dt, _), Some((t, i))) = (self.tcx.kind(args[0]).clone(), ti) {
            if let Some(k) = self.vtable_methods(dt).iter().position(|&y| y == (t, i)) {
                if self.dispatchable(t, i) {
                    return Callee::Virtual(k as u32, f);
                }
                let fd = self.tcx.func(f);
                let (file, sp) = (fd.file, fd.span);
                self.unsupported(file, sp, "this use of a `dyn`");
                return Callee::Fn(f);
            }
        }
        let generic = args.iter().any(|&t| has_param(&self.tcx, t));
        if matches!(self.fninfo[f.0 as usize].src, FnSrc::FnCall(..)) {
            // (concrete: `instantiate`'s `fn_call` rewrites the call)
            return Callee::Trait(f, args);
        }
        if self.trait_decls.contains_key(&f) {
            if generic {
                return Callee::Trait(f, args);
            }
            return match self.resolve_trait_call(f, &args) {
                Some((m, margs)) if m == f => Callee::Fn(self.instance(f, margs)),
                Some((m, margs)) => self.callee(m, margs),
                None => {
                    let fd = self.tcx.func(f);
                    let (file, sp, sym) = (fd.file, fd.span, fd.symbol.clone());
                    // (G199: E0275, at the body being built if any)
                    if self.sel_overflow {
                        if self.cur_fn.is_none() {
                            self.overflow_err(file, sp);
                        }
                        return Callee::Fn(f);
                    }
                    let m = cat(&["calling `", &sym, "` of a compiler-known impl (for `", &self.ty_str(args[0]), "`)"]);
                    self.unsupported(file, sp, &m);
                    Callee::Fn(f)
                }
            };
        }
        if let Some((disp, dbg)) = self.fmt_markers {
            if (f == disp || f == dbg) && !generic {
                let t = args[0];
                return Callee::Fn(if f == dbg { crate::ir::build::debug_fn(self, t) } else { crate::ir::build::display_fn(self, t) });
            }
        }
        if generic {
            Callee::Generic(f, args)
        } else {
            Callee::Fn(self.instance(f, args))
        }
    }

    /// The vtable of concrete `ty` as `dyn` type `d` (3.4.5), made once:
    /// each slot `ty`'s method, as a call resolves it (a closure's body for
    /// an Fn trait's call), or None (3.4.3); its drop glue registered.
    pub fn vtable(&mut self, ty: TyId, d: TyId) -> crate::ty::DataId {
        if let Some(v) = self.vtables.iter().find(|v| v.0 == ty && v.1 == d) {
            return v.2;
        }
        let TyKind::Dyn(tr, args) = self.tcx.kind(d).clone() else { return crate::ty::DataId(0) };
        let bs = self.bound_closure(&[super::traits::Bound { ty, tr, args }]);
        let mut methods = Vec::new();
        for (t, i) in self.vtable_methods(tr) {
            let (f, a) = match (self.tcx.kind(ty).clone(), i) {
                _ if !self.dispatchable(t, i) => (FnId(u32::MAX), Vec::new()),
                // G243: FnOnce's slot (only in a `dyn FnOnce`'s vtable): the
                // shim taking the `Box<C>`
                (TyKind::Closure(..), u32::MAX) if self.fn_kind(t) == Some(crate::ty::ClosureKind::FnOnce) => {
                    if self.fn_kind(tr) == Some(crate::ty::ClosureKind::FnOnce) {
                        let bt = self.tcx.intern(TyKind::Adt(self.lang_box.unwrap_or(crate::ty::AdtId(0)), alloc::vec![ty]));
                        (crate::ir::build::once_shim(self, bt), Vec::new())
                    } else {
                        (FnId(u32::MAX), Vec::new())
                    }
                }
                (TyKind::Closure(c, pa), u32::MAX) => (self.tcx.closures[c.0 as usize].body, pa),
                (_, u32::MAX) => {
                    self.unsupported(crate::diag::FileId(0), Sp::default(), "this use of a `dyn`");
                    (FnId(u32::MAX), Vec::new())
                }
                _ => {
                    let mut targs = alloc::vec![ty];
                    targs.extend(bs.iter().find(|b| b.tr == t).map_or(Vec::new(), |b| b.args.clone()));
                    (self.traits[t as usize].items[i as usize].decl, targs)
                }
            };
            methods.push(match (f.0 != u32::MAX).then(|| self.callee(f, a)) {
                Some(Callee::Fn(f)) => Some(f),
                _ => None,
            });
        }
        crate::ir::build::drop_glue(self, ty);
        let id = self.tcx.add_data(crate::ty::DataDef::Vtable { ty, methods });
        self.vtables.push((ty, d, id));
        id
    }

    /// The generic stand-in for `display_fn(T)` (or `debug_fn(T)`) in a
    /// generic body: `fn(*const u8, *mut u8) -> i32`, generic over T, with
    /// no body; `callee` maps it to the concrete type's at instantiation.
    pub fn fmt_marker(&mut self, debug: bool) -> FnId {
        if self.fmt_markers.is_none() {
            let p = self.p;
            let mut ids = [FnId(0); 2];
            for (i, n) in ["rs.disp", "rs.dbg"].iter().enumerate() {
                let symbol = self.unique_symbol(n);
                let name = self.sy.intern(n.as_bytes());
                let params = alloc::vec![p.ptr_c, p.ptr_m];
                self.tcx.fns.push(FnDef { name, symbol, kind: crate::ty::FnKind::Local, params, ret: p.i32_, diverges: false, regions: None, span: Sp::default(), file: crate::diag::FileId(0), generics: 1, copy_params: 0, instance_of: None });
                self.fninfo.push(FnInfo { src: FnSrc::Instance, body: None, file: crate::diag::FileId(0), scope: self.prelude, params: Vec::new(), self_ty: None, lts: None, parent_generics: 0, bounds: Vec::new() });
                ids[i] = FnId(self.tcx.fns.len() as u32 - 1);
            }
            self.fmt_markers = Some((ids[0], ids[1]));
        }
        let (d, g) = self.fmt_markers.unwrap_or((FnId(0), FnId(0)));
        if debug {
            g
        } else {
            d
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
            if !self.generic_store.contains(g) && (self.lazy.contains(&g) || !self.std_lib.as_ref().is_some_and(|l| l.std_fn(g).is_some())) {
                i += 1;
                continue;
            }
            self.inst_queue.swap_remove(i);
            self.inst_depth = depth;
            let body = self.instantiate(g, f, &args);
            self.inst_depth = 0;
            if self.inst_wait {
                // (a constant call's body to check first)
                self.inst_wait = false;
                self.inst_queue.insert(i, (f, depth));
                i += 1;
                continue;
            }
            let Some(body) = body else { continue };
            self.instances_built += 1;
            self.push_body(body);
            self.flush(sink);
            i = 0;
        }
    }

    /// Generic `g`'s stored body (std's from std.rmeta, in the crate's ids).
    fn stored_body(&mut self, g: FnId) -> crate::meta::R<Option<Body>> {
        match self.std_lib.as_mut() {
            Some(l) if !self.generic_store.contains(g) => l.body(g),
            _ => self.generic_store.get(g),
        }
    }

    /// A copy of generic `g`'s stored body for instance `f` at `args`.
    fn instantiate(&mut self, g: FnId, f: FnId, args: &[TyId]) -> Option<Body> {
        let got = self.stored_body(g);
        let mut b = match got {
            Ok(Some(b)) => b,
            Ok(None) => return None,
            Err(er) => {
                self.store_error(g, er);
                return None;
            }
        };
        b.func = f;
        let tcx = &mut self.tcx;
        for l in b.locals.iter_mut() {
            l.ty = tcx.subst(l.ty, args);
        }
        // The generic body's drop elaboration used its box_frees (its
        // box_free calls are Call terminators, substituted below); an
        // instance is never elaborated itself.
        b.box_frees.clear();
        let mut calls: Vec<(usize, FnId, Vec<TyId>)> = Vec::new();
        // (size_of, is_copy, needs_drop: known now, branches on them too)
        let mut fold = false;
        for (bi, bl) in b.blocks.iter_mut().enumerate() {
            bl.stmts.retain(|s| !matches!(s.kind, StmtKind::Ascribe(..) | StmtKind::AscribeCall { .. } | StmtKind::AscribePlace(..)));
            for s in bl.stmts.iter_mut() {
                if let StmtKind::Assign(_, rv) = &mut s.kind {
                    subst_rvalue(tcx, rv, args);
                    fold |= matches!(rv, Rvalue::NullaryOp(..));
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
                        Callee::Generic(h, targs) | Callee::Trait(h, targs) => {
                            let targs: Vec<TyId> = targs.iter().map(|&t| tcx.subst(t, args)).collect();
                            calls.push((bi, *h, targs));
                        }
                        Callee::Fn(_) | Callee::Virtual(..) => {}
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
        // C1: a call of a fn with no arguments whose body is a constant
        // (`__rsc_spec()`, `min_non_zero_cap()`, at these types) becomes
        // the constant, and the branches on it go one way: the arm not
        // taken is dropped before its callees become instances
        let n = calls.len();
        calls.retain(|&(bi, h, ref targs)| {
            let TermKind::Call { args: ops, dest, target: Some(t), .. } = &b.blocks[bi].term.kind else { return true };
            if !ops.is_empty() || !dest.proj.is_empty() {
                return true;
            }
            let (dest, t) = (dest.clone(), *t);
            let Some(v) = self.const_call(h, targs, 0) else { return true };
            let ty = b.locals[dest.local.0 as usize].ty;
            let bl = &mut b.blocks[bi];
            bl.stmts.push(crate::ir::Stmt { kind: StmtKind::Assign(dest, Rvalue::Use(Operand::Const(Const { ty, kind: ConstKind::Int(v) }))), span: bl.term.span });
            bl.term.kind = TermKind::Goto(t);
            false
        });
        if self.inst_wait {
            return None;
        }
        if fold || calls.len() < n {
            for _ in 0..4 {
                if !fold_branches(&mut self.tcx, &mut b) {
                    break;
                }
                let Some(map) = drop_dead_blocks(&mut b) else { break };
                calls.retain_mut(|c| {
                    c.0 = map[c.0] as usize;
                    c.0 != u32::MAX as usize
                });
            }
        }
        for (bi, h, targs) in calls {
            if let FnSrc::FnCall(k, _) = self.fninfo[h.0 as usize].src {
                self.fn_call(&mut b, bi, k, targs);
                continue;
            }
            // `Clone::clone` of a Copy type: a copy, not a call
            if self.is_copy_clone(h, &targs) {
                let bl = &mut b.blocks[bi];
                if let TermKind::Call { args: ops, dest, target: Some(t), .. } = &bl.term.kind {
                    if let [Operand::Copy(p) | Operand::Move(p)] = &ops[..] {
                        let rv = Rvalue::Use(Operand::Copy(crate::ir::build::proj(p, crate::ir::Proj::Deref)));
                        bl.stmts.push(crate::ir::Stmt { kind: StmtKind::Assign(dest.clone(), rv), span: bl.term.span });
                        bl.term.kind = TermKind::Goto(*t);
                        continue;
                    }
                }
            }
            let c = self.callee(h, targs);
            // a `#[track_caller]` impl method or compiler-known operator
            // (`rs.op`) of a declaration without it: this call's location,
            // or (in a `#[track_caller]` fn) its caller's, the last argument
            let loc = match c {
                Callee::Fn(x) if self.is_track_caller(x) && !self.is_track_caller(h) => Some(if self.is_track_caller(g) {
                    Operand::Copy(Place::local(Local(b.arg_count)))
                } else {
                    let d = self.loc_data(b.file, b.blocks[bi].term.span.lo);
                    Operand::Const(Const { ty: self.p.ptr_c, kind: ConstKind::DataAddr(d) })
                }),
                _ => None,
            };
            if let TermKind::Call { func, args, .. } = &mut b.blocks[bi].term.kind {
                *func = c;
                if let Some(l) = loc {
                    args.push(l);
                }
            }
        }
        // Drops: of a type that turns out to need none, a goto; else its
        // glue is registered
        for bi in 0..b.blocks.len() {
            let TermKind::Drop { place, target } = &b.blocks[bi].term.kind else { continue };
            let (place, target) = (place.clone(), *target);
            let t = place_ty(&mut self.tcx, &b, &place);
            if crate::ir::build::drop_glue(self, t).is_none() {
                b.blocks[bi].term.kind = TermKind::Goto(target);
            }
        }
        // generic fn addresses (their arguments substituted above)
        let (file, sp) = (b.file, b.span);
        each_operand(&mut b, &mut |o| {
            if let Operand::Const(c) = o {
                if let ConstKind::Vtable(t, d) = c.kind {
                    let t = self.tcx.subst(t, args);
                    c.kind = ConstKind::DataAddr(self.vtable(t, d));
                }
                if let ConstKind::GenericFnAddr(h, targs) = &c.kind {
                    let (h, targs) = (*h, targs.clone());
                    if let Callee::Fn(x) = self.callee(h, targs) {
                        if self.is_track_caller(x) {
                            self.unsupported(file, sp, "the address of a `#[track_caller]` fn");
                        }
                        c.kind = ConstKind::FnAddr(x);
                    }
                }
            }
        });
        Some(b)
    }
}

impl Sema {
    /// The value of a call of `h` at concrete `targs`, a fn of no
    /// arguments returning bool or an unsigned int, when its body computes
    /// a constant: it is run here, through the calls of the same kind it
    /// makes (bit operations, compares, casts, `size_of`, branches). None
    /// for anything else: the call stays.
    fn const_call(&mut self, h: FnId, targs: &[TyId], depth: u32) -> Option<u64> {
        // the fn a call resolves to, as `callee` has it
        let (mut f, mut a) = (h, targs.to_vec());
        let mut k = 0;
        loop {
            if depth > 8 || k > 4 || a.iter().any(|&t| has_param(&self.tcx, t)) || matches!(self.fninfo[f.0 as usize].src, FnSrc::FnCall(..)) {
                return None;
            }
            if !self.trait_decls.contains_key(&f) {
                break;
            }
            if matches!(self.tcx.kind(*a.first()?), TyKind::Dyn(..)) {
                return None;
            }
            let (m, ma) = self.resolve_trait_call(f, &a)?;
            let default = m == f;
            (f, a, k) = (m, ma, k + 1);
            if default {
                break;
            }
        }
        // a generic fn's (a stored body: the same with std imported or
        // embedded)
        let fd = self.tcx.func(f);
        if !fd.params.is_empty() || fd.generics == 0 {
            return None;
        }
        let ret = fd.ret;
        let ret = self.tcx.subst(ret, &a);
        uint_bits(&self.tcx, ret)?;
        // std's is in std.rmeta whether or not it's needed yet; one checked
        // from source is waited for (the instance is built once it's
        // stored)
        if !self.generic_store.contains(f) && !self.std_lib.as_ref().is_some_and(|l| l.std_fn(f).is_some()) {
            if self.std_lib.is_none() && (self.lazy.contains(&f) || self.queue[self.queue_done..].contains(&f)) {
                self.need(f);
                self.inst_wait = true;
            }
            return None;
        }
        let b = self.stored_body(f).ok()??;
        let mut vals: Vec<Option<u64>> = alloc::vec![None; b.locals.len()];
        let mut bi = 0;
        for _ in 0..64 {
            let bl = b.blocks.get(bi)?;
            for s in bl.stmts.iter() {
                match &s.kind {
                    StmtKind::Assign(p, rv) if p.proj.is_empty() => {
                        let t = self.tcx.subst(b.locals[p.local.0 as usize].ty, &a);
                        vals[p.local.0 as usize] = Some(rvalue_val(&mut self.tcx, &b, &vals, &a, rv, t)?);
                    }
                    StmtKind::StorageLive(_) | StmtKind::StorageDead(_) | StmtKind::FakeRead(_) => {}
                    _ => return None,
                }
            }
            bi = match &bl.term.kind {
                TermKind::Goto(t) | TermKind::FalseEdge { real: t, .. } => t.0 as usize,
                TermKind::SwitchInt { discr, targets, otherwise } => {
                    let v = operand_val(&mut self.tcx, &b, &vals, &a, discr)?;
                    targets.iter().find(|x| x.0 == v).map_or(*otherwise, |x| x.1).0 as usize
                }
                TermKind::Return => return vals[0],
                TermKind::Call { func: Callee::Generic(h, ts) | Callee::Trait(h, ts), args, dest, target: Some(t) } if args.is_empty() && dest.proj.is_empty() => {
                    let ts: Vec<TyId> = ts.iter().map(|&x| self.tcx.subst(x, &a)).collect();
                    vals[dest.local.0 as usize] = Some(self.const_call(*h, &ts, depth + 1)?);
                    t.0 as usize
                }
                _ => return None,
            };
        }
        None
    }

    /// Block `bi`'s call of `rs.call.K.N` at concrete `targs` (`[Self, args..,
    /// Output]`), in an instance: through `&F` and `&mut F` to F's own call
    /// (the environment reborrowed, std's blanket impls), then to a
    /// closure's body (an Fn closure's under FnMut: `&*env`), the FnOnce
    /// shim (an Fn or FnMut closure by value), or a fn item or pointer
    /// itself (the environment dropped from the arguments).
    fn fn_call(&mut self, b: &mut Body, bi: usize, k: u8, targs: Vec<TyId>) {
        use crate::ty::{ClosureKind as K, Mutbl};
        let mut k = [K::Fn, K::FnMut, K::FnOnce][k as usize & 3];
        let mut st = targs[0];
        let span = b.blocks[bi].term.span;
        let TermKind::Call { args, .. } = &b.blocks[bi].term.kind else { return };
        let mut env = args[0].clone();
        // `rv` into a new temporary of type `t`, before the call
        let temp = |b: &mut Body, t: TyId, rv: Rvalue| -> Operand {
            let l = Local(b.locals.len() as u32);
            b.locals.push(crate::ir::LocalDecl { ty: t, kind: crate::ir::LocalKind::Temp, mutable: false, name: None, span });
            b.blocks[bi].stmts.push(crate::ir::Stmt { kind: StmtKind::Assign(Place::local(l), rv), span });
            Operand::Move(Place::local(l))
        };
        // `env` reborrowed as `&(*env)..` (`&mut`)
        let reborrow = |s: &mut Sema, b: &mut Body, env: &Operand, derefs: usize, m: Mutbl, t: TyId| -> Operand {
            let (Operand::Copy(p) | Operand::Move(p)) = env else { return env.clone() };
            let mut q = p.clone();
            q.proj.extend((0..derefs).map(|_| crate::ir::Proj::Deref));
            let rt = s.tcx.intern(TyKind::Ref(m, t));
            let bk = if m == Mutbl::Mut { crate::ir::BorrowKind::Mut } else { crate::ir::BorrowKind::Shared };
            temp(b, rt, Rvalue::Ref(bk, q))
        };
        let (callee, drop_env) = loop {
            match self.tcx.kind(st).clone() {
                TyKind::Ref(m, x) => {
                    let inner = if m == Mutbl::Mut { K::FnMut } else { K::Fn };
                    if k != K::FnOnce {
                        env = reborrow(self, b, &env, 2, m, x);
                    }
                    (k, st) = (inner, x);
                }
                TyKind::Closure(c, pa) => {
                    let (ck, bf) = (self.tcx.closures[c.0 as usize].kind, self.tcx.closures[c.0 as usize].body);
                    if k == K::FnOnce && ck != K::FnOnce {
                        break (Callee::Fn(crate::ir::build::once_shim(self, st)), false);
                    }
                    if k == K::FnMut && ck == K::Fn {
                        env = reborrow(self, b, &env, 1, Mutbl::Not, st);
                    }
                    break (self.callee(bf, pa), false);
                }
                TyKind::FnDef(f, fa) => break (self.callee(f, fa), true),
                // `&dyn Fn(..)` (3.4.9): the vtable's call, `env` the `&dyn`
                TyKind::Dyn(..) if k != K::FnOnce => {
                    let Some(h) = self.fn_calls.iter().find(|x| x.0 == k as u8 && x.1 as usize == targs.len() - 2).map(|x| x.2) else { return };
                    break (self.callee(h, alloc::vec![st]), false);
                }
                TyKind::FnPtr(..) => {
                    // the pointer, copied out to a local (codegen calls
                    // through a local)
                    let p = match (&env, k) {
                        (Operand::Copy(p) | Operand::Move(p), K::Fn | K::FnMut) => Operand::Copy(crate::ir::build::proj(p, crate::ir::Proj::Deref)),
                        _ => env.clone(),
                    };
                    break (Callee::Ptr(temp(b, st, Rvalue::Use(p))), true);
                }
                _ => {
                    let m = cat(&["a call of `", &self.ty_str(st), "` through an Fn trait"]);
                    self.unsupported(b.file, span, &m);
                    return;
                }
            }
        };
        // G88: a `#[track_caller]` fn item called through the Fn traits
        // (`.map(Option::unwrap)`): rustc's location, its Fn impl's
        let loc = match callee {
            Callee::Fn(x) if self.is_track_caller(x) => {
                let d = self.fn_impl_loc();
                Some(Operand::Const(Const { ty: self.p.ptr_c, kind: ConstKind::DataAddr(d) }))
            }
            _ => None,
        };
        if let TermKind::Call { func, args, .. } = &mut b.blocks[bi].term.kind {
            *func = callee;
            if drop_env {
                args.remove(0);
            } else {
                args[0] = env;
            }
            args.extend(loc);
        }
    }

    /// `need` every fn `b` calls or takes the address of (a std-lite
    /// one's body is checked then), an instance's generic for it.
    pub fn need_refs(&mut self, b: &mut Body) {
        let mut fs: Vec<FnId> = Vec::new();
        for bl in b.blocks.iter() {
            if let TermKind::Call { func: Callee::Fn(h) | Callee::Generic(h, _) | Callee::Trait(h, _), .. } = &bl.term.kind {
                fs.push(*h);
            }
        }
        let mut vts = Vec::new();
        each_operand(b, &mut |o| {
            if let Operand::Const(c) = o {
                match c.kind {
                    ConstKind::FnAddr(h) | ConstKind::GenericFnAddr(h, _) => fs.push(h),
                    ConstKind::DataAddr(d) => vts.push(d),
                    _ => {}
                }
            }
        });
        // a vtable's methods (G122: a std adapter's `next`, an instance of
        // a lazy std generic, named by nothing else)
        for d in vts {
            if let crate::ty::DataDef::Vtable { methods, .. } = &self.tcx.data[d.0 as usize] {
                fs.extend(methods.iter().flatten());
            }
        }
        for f in fs {
            let g = self.tcx.func(f).instance_of.as_ref().map_or(f, |x| x.0);
            self.need(g);
        }
    }
}

/// The type of place `p` in body `b`.
pub fn place_ty(tcx: &mut Tcx, b: &Body, p: &crate::ir::Place) -> TyId {
    use crate::ir::Proj;
    let mut t = b.locals[p.local.0 as usize].ty;
    let mut variant = 0u32;
    for x in p.proj.iter() {
        t = match (*x, tcx.kind(t).clone()) {
            (Proj::Deref, TyKind::Ref(_, i)) | (Proj::Deref, TyKind::RawPtr(_, i)) => i,
            (Proj::Deref, TyKind::Adt(a, args)) if Some(a) == tcx.lang.boxed => args[0],
            (Proj::Field(n), TyKind::Tuple(ts)) => ts[n as usize],
            (Proj::Field(n), TyKind::Adt(a, args)) => tcx.field_ty(a, &args, variant, n),
            (Proj::Field(n), TyKind::Closure(c, args)) => {
                let t = tcx.closures[c.0 as usize].upvars[n as usize].ty;
                tcx.subst(t, &args)
            },
            (Proj::Index(_) | Proj::ConstIndex { .. }, TyKind::Array(e, _) | TyKind::Slice(e)) => e,
            (Proj::Subslice { from, to, from_end: false }, TyKind::Array(e, _)) => tcx.intern(TyKind::Array(e, to.saturating_sub(from))),
            (Proj::Subslice { .. }, TyKind::Slice(e)) => tcx.intern(TyKind::Slice(e)),
            (Proj::Downcast(v), _) => {
                variant = v;
                continue;
            }
            _ => t,
        };
        variant = 0;
    }
    t
}

/// The bits of bool (1) or an unsigned int type.
fn uint_bits(tcx: &Tcx, t: TyId) -> Option<u32> {
    match tcx.kind(t) {
        TyKind::Bool => Some(1),
        TyKind::Int(i) if !i.signed() => Some(i.size() * 8),
        _ => None,
    }
}

/// The value of `o` (a bool or unsigned int constant, or a local whose
/// value is known), in body `b` at type arguments `a`.
fn operand_val(tcx: &mut Tcx, b: &Body, vals: &[Option<u64>], a: &[TyId], o: &Operand) -> Option<u64> {
    let (v, t) = match o {
        Operand::Const(Const { ty, kind: ConstKind::Int(v) }) => (*v, *ty),
        Operand::Copy(p) | Operand::Move(p) if p.proj.is_empty() => (vals[p.local.0 as usize]?, b.locals[p.local.0 as usize].ty),
        _ => return None,
    };
    let t = if a.is_empty() { t } else { tcx.subst(t, a) };
    uint_bits(tcx, t)?;
    Some(v)
}

/// The value of `rv`, of type `t` (bool or an unsigned int), when its
/// operands' values are known.
fn rvalue_val(tcx: &mut Tcx, b: &Body, vals: &[Option<u64>], a: &[TyId], rv: &Rvalue, t: TyId) -> Option<u64> {
    use crate::ir::{BinOp as O, NullOp};
    let w = uint_bits(tcx, t)?;
    let v = match rv {
        // (an operand of bool or an unsigned type: zero-extended or
        // truncated to `t`)
        Rvalue::Use(o) | Rvalue::Cast(_, o, _) => operand_val(tcx, b, vals, a, o)?,
        Rvalue::UnOp(crate::ir::UnOp::Not, o) => !operand_val(tcx, b, vals, a, o)?,
        Rvalue::BinOp(op, x, y) => {
            let (x, y) = (operand_val(tcx, b, vals, a, x)?, operand_val(tcx, b, vals, a, y)?);
            match op {
                O::BitAnd => x & y,
                O::BitOr => x | y,
                O::BitXor => x ^ y,
                O::Eq => (x == y) as u64,
                O::Ne => (x != y) as u64,
                O::Lt => (x < y) as u64,
                O::Le => (x <= y) as u64,
                O::Gt => (x > y) as u64,
                O::Ge => (x >= y) as u64,
                _ => return None,
            }
        }
        Rvalue::NullaryOp(op, x) => {
            let x = if a.is_empty() { *x } else { tcx.subst(*x, a) };
            if *op == NullOp::IsCopy {
                tcx.is_copy(x) as u64
            } else if *op == NullOp::NeedsDrop {
                tcx.needs_drop(x)? as u64
            } else {
                let mut ls = crate::codegen::layout::Layouts::new();
                let l = ls.of(tcx, x);
                let un = l.class == crate::codegen::layout::Class::Unsized;
                match op {
                    NullOp::IsSized => !un as u64,
                    // (dyn: no element, never folded)
                    _ if un && l.elem.is_none() => return None,
                    NullOp::ElemSize => l.elem.map_or(0, |e| e.1) as u64,
                    NullOp::SizeOf => l.size as u64,
                    _ => l.align as u64,
                }
            }
        }
        _ => return None,
    };
    Some(if w == 64 { v } else { v & ((1u64 << w) - 1) })
}

/// The branches of `b` on a value known at instantiation (a local of bool
/// or unsigned type assigned once, from constants), made gotos. Whether
/// any was.
fn fold_branches(tcx: &mut Tcx, b: &mut Body) -> bool {
    // how often each local is assigned (2: more, or borrowed, an argument)
    let mut defs = alloc::vec![0u8; b.locals.len()];
    for d in defs.iter_mut().take(b.arg_count as usize + 1) {
        *d = 2;
    }
    let def = |defs: &mut [u8], p: &Place| {
        let d = &mut defs[p.local.0 as usize];
        *d = if p.proj.is_empty() { *d + (*d < 2) as u8 } else { 2 };
    };
    for bl in b.blocks.iter() {
        for s in bl.stmts.iter() {
            match &s.kind {
                StmtKind::Assign(p, rv) => {
                    def(&mut defs, p);
                    if let Rvalue::Ref(_, q) = rv {
                        defs[q.local.0 as usize] = 2;
                    }
                }
                StmtKind::SetDiscriminant(p, _) => defs[p.local.0 as usize] = 2,
                _ => {}
            }
        }
        if let TermKind::Call { dest, .. } = &bl.term.kind {
            def(&mut defs, dest);
        }
    }
    let mut vals: Vec<Option<u64>> = alloc::vec![None; b.locals.len()];
    let mut more = true;
    while more {
        more = false;
        for bl in b.blocks.iter() {
            for s in bl.stmts.iter() {
                let StmtKind::Assign(p, rv) = &s.kind else { continue };
                let l = p.local.0 as usize;
                if defs[l] == 1 && vals[l].is_none() {
                    vals[l] = rvalue_val(tcx, b, &vals, &[], rv, b.locals[l].ty);
                    more |= vals[l].is_some();
                }
            }
        }
    }
    let mut any = false;
    for bi in 0..b.blocks.len() {
        let TermKind::SwitchInt { discr, targets, otherwise } = &b.blocks[bi].term.kind else { continue };
        let Some(v) = operand_val(tcx, b, &vals, &[], discr) else { continue };
        let t = targets.iter().find(|x| x.0 == v).map_or(*otherwise, |x| x.1);
        b.blocks[bi].term.kind = TermKind::Goto(t);
        any = true;
    }
    any
}

/// Drops the blocks of `b` that block 0 doesn't reach, renumbering the
/// rest: the map from old numbers to new (u32::MAX: dropped), or None
/// when every block is reached.
fn drop_dead_blocks(b: &mut Body) -> Option<Vec<u32>> {
    use crate::ir::Bb;
    fn each_succ(t: &mut TermKind, f: &mut dyn FnMut(&mut Bb)) {
        match t {
            TermKind::Goto(x) | TermKind::Assert { target: x, .. } | TermKind::Drop { target: x, .. } | TermKind::Call { target: Some(x), .. } => f(x),
            TermKind::SwitchInt { targets, otherwise, .. } => {
                targets.iter_mut().for_each(|x| f(&mut x.1));
                f(otherwise);
            }
            TermKind::FalseEdge { real, imaginary } => {
                f(real);
                f(imaginary);
            }
            _ => {}
        }
    }
    let n = b.blocks.len();
    let mut map = alloc::vec![u32::MAX; n];
    let mut work = alloc::vec![0usize];
    map[0] = 0;
    while let Some(i) = work.pop() {
        each_succ(&mut b.blocks[i].term.kind, &mut |x| {
            if map[x.0 as usize] != 0 {
                map[x.0 as usize] = 0;
                work.push(x.0 as usize);
            }
        });
    }
    let mut k = 0;
    for m in map.iter_mut() {
        if *m == 0 {
            *m = k;
            k += 1;
        }
    }
    if k as usize == n {
        return None;
    }
    let mut i = 0;
    b.blocks.retain(|_| {
        i += 1;
        map[i - 1] != u32::MAX
    });
    for bl in b.blocks.iter_mut() {
        each_succ(&mut bl.term.kind, &mut |x| x.0 = map[x.0 as usize]);
    }
    Some(map)
}

fn subst_op(tcx: &mut Tcx, o: &mut Operand, args: &[TyId]) {
    if let Operand::Const(c) = o {
        c.ty = tcx.subst(c.ty, args);
        if let ConstKind::GenericFnAddr(_, ts) = &mut c.kind {
            for t in ts.iter_mut() {
                *t = tcx.subst(*t, args);
            }
        }
    }
}

/// Every operand of `b`, statements and terminators.
fn each_operand(b: &mut Body, f: &mut dyn FnMut(&mut Operand)) {
    for bl in b.blocks.iter_mut() {
        for s in bl.stmts.iter_mut() {
            if let StmtKind::Assign(_, rv) = &mut s.kind {
                match rv {
                    Rvalue::Use(o) | Rvalue::Repeat(o, _) | Rvalue::UnOp(_, o) | Rvalue::Cast(_, o, _) => f(o),
                    Rvalue::BinOp(_, x, y) | Rvalue::CheckedBinOp(_, x, y) | Rvalue::Subslice(_, _, x, y) => {
                        f(x);
                        f(y);
                    }
                    Rvalue::Aggregate(_, ops) => ops.iter_mut().for_each(&mut *f),
                    Rvalue::Ref(..) | Rvalue::Discriminant(_) | Rvalue::Len(_) | Rvalue::NullaryOp(..) => {}
                }
            }
        }
        match &mut bl.term.kind {
            TermKind::SwitchInt { discr, .. } => f(discr),
            TermKind::Call { func, args, .. } => {
                if let Callee::Ptr(o) = func {
                    f(o);
                }
                args.iter_mut().for_each(&mut *f);
            }
            TermKind::Assert { cond, msg, .. } => {
                f(cond);
                if let crate::ir::AssertKind::Bounds { len, index } = msg {
                    f(len);
                    f(index);
                }
            }
            _ => {}
        }
    }
}

fn subst_rvalue(tcx: &mut Tcx, rv: &mut Rvalue, args: &[TyId]) {
    match rv {
        // G153: `[x; N]`'s marker count, as the array type's length
        Rvalue::Repeat(o, n) if *n >= crate::ty::LENP => {
            subst_op(tcx, o, args);
            let u = tcx.intern(TyKind::Tuple(Vec::new()));
            let a = tcx.intern(TyKind::Array(u, *n));
            let a = tcx.subst(a, args);
            if let TyKind::Array(_, m) = *tcx.kind(a) {
                *n = m;
            }
        }
        Rvalue::Use(o) | Rvalue::Repeat(o, _) | Rvalue::UnOp(_, o) => subst_op(tcx, o, args),
        Rvalue::BinOp(_, a, b) | Rvalue::CheckedBinOp(_, a, b) | Rvalue::Subslice(_, _, a, b) => {
            subst_op(tcx, a, args);
            subst_op(tcx, b, args);
        }
        Rvalue::Cast(_, o, t) => {
            subst_op(tcx, o, args);
            *t = tcx.subst(*t, args);
        }
        Rvalue::NullaryOp(_, t) => *t = tcx.subst(*t, args),
        Rvalue::Aggregate(k, ops) => {
            match k {
                AggKind::Array(t) | AggKind::FatPtr(t) => *t = tcx.subst(*t, args),
                AggKind::Adt(_, _, ts) | AggKind::Closure(_, ts) => {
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
                    Rvalue::NullaryOp(..) => {}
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
