//! Closures (M6, docs/rsc-m6-closures-borrowck.md section 4): a closure
//! expression's body becomes a FnDef of its own, built here from the
//! parent's tables with the outer variables as stand-in locals; its
//! capture analysis reads their uses from that IR (1.1's rules), rewrites
//! them to the environment (`(*_1).k`, `*(*_1).k`, `_1.k`), and fills the
//! closure's `ClosureDef`; the parent then builds the environment, an
//! `AggKind::Closure` aggregate. Calls through the Fn traits, and the one
//! shim (FnOnce of an Fn or FnMut closure), are here too.
//!
//! Known divergences from rustc (misses only, never false rejects):
//! - the body's parameter and result lifetimes are fresh, unrelated to
//!   the environment's, so borrowck checks them less than rustc;
//! - mutating a by-value capture of an immutable binding in a `move`
//!   closure is accepted (rustc: E0594);
//! - mutating through an immutable binding's place (`*r = ..`, r: &mut)
//!   is a Unique capture, as rustc's, but assigning an immutable binding
//!   itself is too, where rustc says E0594.

use alloc::vec::Vec;

use super::*;
use crate::sema::typeck::ClosureTy;
use crate::sema::{FnInfo, FnSrc, ParamInfo};
use crate::ty::{CaptureKind, ClosureDef, ClosureKind, FnDef, FnKind, SigRegions, Upvar};

/// How a place is used, weakest first (the capture kinds' order too:
/// Shared, Unique, Mut, ByValue).
const READ: u8 = 0;
const UNIQ: u8 = 1;
const MUT: u8 = 2;
const MOVE: u8 = 3;

/// A capture: the root (an index into the roots), the place's projection,
/// its capture kind (READ..MOVE as Shared..ByValue), its span.
struct Cap {
    root: usize,
    proj: Vec<Proj>,
    kind: u8,
    span: Sp,
}

impl B<'_> {
    /// The stand-in local of outer variable `v` in a closure's body.
    pub(super) fn root(&mut self, v: VarId, span: Sp) -> Local {
        if let Some(r) = self.roots.iter_mut().find(|r| r.0 == v) {
            r.2 = r.2.min(span.lo);
            return r.1;
        }
        let vi = self.t.vars[v as usize];
        let l = self.new_local(vi.ty, LocalKind::User, vi.mutable, Some(vi.name), vi.sp);
        self.roots.push((v, l, span.lo));
        l
    }

    /// A closure expression: its body (pushed as a body of its own), then
    /// its environment into `dest`.
    #[inline(never)]
    pub(super) fn closure_expr(&mut self, dest: Place, e: ExprId, c: ast::ClosureId) {
        let span = self.sp(e);
        let Some(ct) = self.t.closure(e).cloned() else { return };
        let ac = self.ast[c];
        let parent = self.s.tcx.closures[ct.id.0 as usize].parent;
        let (g, cp, psym) = {
            let fd = self.s.tcx.func(parent);
            (fd.generics, fd.copy_params, fd.symbol.clone())
        };
        let pi = &self.s.fninfo[parent.0 as usize];
        let (scope, self_ty, bounds) = (pi.scope, pi.self_ty, pi.bounds.clone());
        let symbol = self.s.unique_symbol(&cat(&[&psym, ".closure"]));
        let name = self.s.sy.intern(b"{closure}");
        let p = self.s.p;
        let mut params = alloc::vec![p.unit];
        params.extend_from_slice(&ct.params);
        let ps: &[ast::ClosureParam] = self.ast.list(ac.params);
        let mut infos = alloc::vec![ParamInfo { name: None, mutable: false, sp: span }];
        let mut simple = Vec::new();
        for q in ps.iter() {
            let pat = self.ast[q.pat];
            let s1 = match (pat.kind, self.t.pat_res[q.pat.index()]) {
                (PatKind::Ident { by_ref: false, mutbl, name, sub: None }, crate::sema::typeck::PRes::Binding(v)) => Some((v, mutbl == ast::Mutability::Mut, name)),
                _ => None,
            };
            infos.push(ParamInfo { name: s1.map(|x| x.2), mutable: s1.is_some_and(|x| x.1), sp: pat.sp });
            simple.push(s1);
        }
        let file = self.file;
        self.s.tcx.fns.push(FnDef { name, symbol, kind: FnKind::Local, params, ret: ct.ret, diverges: ct.ret == p.never, regions: None, span, file, generics: g, copy_params: cp, instance_of: None });
        self.s.fninfo.push(FnInfo { src: FnSrc::User, body: None, file, scope, params: infos, self_ty, lts: None, parent_generics: g, bounds });
        let bf = FnId(self.s.tcx.fns.len() as u32 - 1);
        let (mut body, roots) = {
            let mut cb = B::new(&mut *self.s, self.ast, self.t, bf, file, span, ct.ret);
            cb.outer = Some(ct.vars);
            cb.push_scope();
            cb.new_local(p.unit, LocalKind::Arg, true, None, span);
            let mut pats = Vec::new();
            for (i, q) in ps.iter().enumerate() {
                let sp = cb.ast[q.pat].sp;
                let (m, nm) = simple[i].map_or((false, None), |x| (x.1, Some(x.2)));
                let l = cb.new_local(ct.params[i], LocalKind::Arg, m, nm, sp);
                cb.in_scope(l);
                match simple[i] {
                    Some((v, ..)) => cb.var_local[v as usize] = Some(l),
                    None => pats.push((q.pat, l)),
                }
            }
            cb.body.arg_count = 1 + ps.len() as u32;
            cb.push_scope();
            for (pat, l) in pats {
                cb.irrefutable(pat, Place::local(l), span);
            }
            cb.expr_into(Place::local(RETURN_PLACE), ac.body);
            let end = Sp { lo: span.hi.saturating_sub(1), hi: span.hi };
            cb.pop_scope(end);
            cb.pop_scope(end);
            cb.term(TermKind::Return, end);
            let roots = core::mem::take(&mut cb.roots);
            (cb.finish(), roots)
        };
        let caps = captures(self.s, &mut body, &roots, &ct, bf);
        self.s.push_body(body);
        // the environment: each capture's place, borrowed or moved
        let mut ops = Vec::new();
        for (k, cap) in caps.iter().enumerate() {
            let mut pl = self.var_place(roots[cap.root].0, span);
            pl.proj.extend_from_slice(&cap.proj);
            let ut = self.s.tcx.closures[ct.id.0 as usize].upvars[k].ty;
            ops.push(if cap.kind == MOVE {
                self.use_place(pl, ut)
            } else {
                let bk = [BorrowKind::Shared, BorrowKind::Unique, BorrowKind::Mut][cap.kind as usize];
                Operand::Move(Place::local(self.rv_temp(Rvalue::Ref(bk, pl), ut, span)))
            });
        }
        let pargs = match self.s.tcx.kind(self.ety(e)) {
            TyKind::Closure(_, a) => a.clone(),
            _ => Vec::new(),
        };
        self.assign(dest, Rvalue::Aggregate(AggKind::Closure(ct.id, pargs), ops), span);
    }

    /// `f(args)` through an Fn trait (typeck's `Res::FnTrait`): a closure's
    /// body, or (a type parameter) the trait's `call*`, with the
    /// environment first: `&f`, `&mut f` (two-phase) or `f` by the kind.
    #[inline(never)]
    pub(super) fn call_fn_trait(&mut self, dest: Place, e: ExprId, f: ExprId, args: &[ExprId], k: Option<ClosureKind>) {
        let span = self.sp(e);
        let ft = self.adjusted_ty(f, self.ety(f));
        let place = self.place_adj(f);
        let (k, c) = match self.s.tcx.kind(ft).clone() {
            TyKind::Closure(id, pa) => {
                let cd = &self.s.tcx.closures[id.0 as usize];
                let (k, bf) = (cd.kind, cd.body);
                (k, self.s.callee(bf, pa))
            }
            _ => {
                let k = k.unwrap_or(ClosureKind::Fn);
                let d = fn_call_decl(self.s, k, args.len());
                (k, self.s.callee(d, self.t.margs(e).to_vec()))
            }
        };
        let env = match k {
            // G243: `b(..)` of a `Box<dyn FnOnce>`: the Box itself, moved
            // (FnOnce's slot takes it, as `self: Box<Self>`)
            ClosureKind::FnOnce if matches!(self.s.tcx.kind(ft), TyKind::Dyn(..)) && place.proj.last() == Some(&Proj::Deref) => {
                let bp = Place { local: place.local, proj: place.proj[..place.proj.len() - 1].to_vec() };
                let bt = self.place_ty(&bp);
                self.use_place(bp, bt)
            }
            ClosureKind::FnOnce => self.use_place(place, ft),
            _ => {
                let (m, bk) = if k == ClosureKind::Fn { (Mutbl::Not, BorrowKind::Shared) } else { (Mutbl::Mut, BorrowKind::TwoPhaseMut) };
                let rt = self.ty(TyKind::Ref(m, ft));
                Operand::Move(Place::local(self.rv_temp(Rvalue::Ref(bk, place), rt, span)))
            }
        };
        let mut ops = alloc::vec![env];
        ops.extend(self.call_operands(args));
        let div = self.ety(e) == self.s.p.never;
        self.call_into(c, ops, dest, div, span);
    }
}

/// The `call*` of the Fn trait of kind `k` at arity `n`, `rs.call.K.N`:
/// `fn(&Self | &mut Self | Self, A1, .., An) -> O`, generic over `[Self,
/// A1, .., An, O]` (its arguments untupled: 4.4, 4.9). Never has a body:
/// `Callee::Trait` of it in generic bodies, mono's to a closure's body,
/// a shim, or the fn (pointer) itself.
pub fn fn_call_decl(s: &mut Sema, k: ClosureKind, n: usize) -> FnId {
    if let Some(x) = s.fn_calls.iter().find(|x| x.0 == k as u8 && x.1 as usize == n) {
        return x.2;
    }
    let p0 = s.tcx.intern(TyKind::Param(0));
    let me = match k {
        ClosureKind::Fn => s.tcx.intern(TyKind::Ref(Mutbl::Not, p0)),
        ClosureKind::FnMut => s.tcx.intern(TyKind::Ref(Mutbl::Mut, p0)),
        ClosureKind::FnOnce => p0,
    };
    let mut params = alloc::vec![me];
    params.extend((1..=n as u32).map(|i| s.tcx.intern(TyKind::Param(i))));
    let ret = s.tcx.intern(TyKind::Param(n as u32 + 1));
    let kn = ["call", "call_mut", "call_once"][k as usize];
    let symbol = s.unique_symbol(&cat(&["rs.", kn, ".", &crate::sema::num(n as u64)]));
    let name = s.sy.intern(kn.as_bytes());
    let r = (k != ClosureKind::FnOnce) as u32;
    let regions = Some(SigRegions { count: r, refs: (1..=r).collect(), elided: (1..=r).collect(), ..SigRegions::default() });
    s.tcx.fns.push(FnDef { name, symbol, kind: FnKind::Local, params, ret, diverges: false, regions, span: Sp::default(), file: FileId(0), generics: n as u32 + 2, copy_params: 0, instance_of: None });
    s.fninfo.push(FnInfo { src: FnSrc::FnCall(k as u8, n as u8), body: None, file: FileId(0), scope: s.prelude, params: Vec::new(), self_ty: None, lts: None, parent_generics: 0, bounds: Vec::new() });
    let f = FnId(s.tcx.fns.len() as u32 - 1);
    s.fn_calls.push((k as u8, n as u8, f));
    f
}

/// Every place of `b`, mutably, with how it is used (READ..MOVE;
/// FakeReads and AscribePlaces as u8::MAX: not uses) and its span: `f`
/// for places, `g` for the locals named outside one (storage, Ascribe).
#[inline(never)]
fn walk(b: &mut Body, f: &mut dyn FnMut(&mut Place, u8, Sp), g: &mut dyn FnMut(&mut Local)) {
    fn op(o: &mut Operand, sp: Sp, f: &mut dyn FnMut(&mut Place, u8, Sp)) {
        match o {
            Operand::Copy(p) => f(p, READ, sp),
            Operand::Move(p) => f(p, MOVE, sp),
            Operand::Const(_) => {}
        }
    }
    for bl in b.blocks.iter_mut() {
        for st in bl.stmts.iter_mut() {
            let sp = st.span;
            match &mut st.kind {
                StmtKind_::Assign(p, rv) => {
                    match rv {
                        Rvalue::Use(o) | Rvalue::Repeat(o, _) | Rvalue::UnOp(_, o) | Rvalue::Cast(_, o, _) => op(o, sp, f),
                        Rvalue::BinOp(_, x, y) | Rvalue::CheckedBinOp(_, x, y) => {
                            op(x, sp, f);
                            op(y, sp, f);
                        }
                        Rvalue::Aggregate(_, os) => os.iter_mut().for_each(|o| op(o, sp, f)),
                        Rvalue::Ref(bk, q) => f(q, borrow_use(*bk), sp),
                        Rvalue::Subslice(bk, q, x, y) => {
                            f(q, borrow_use(*bk), sp);
                            op(x, sp, f);
                            op(y, sp, f);
                        }
                        Rvalue::Discriminant(q) | Rvalue::Len(q) => f(q, READ, sp),
                        Rvalue::NullaryOp(..) => {}
                    }
                    f(p, MUT, sp);
                }
                StmtKind_::SetDiscriminant(p, _) => f(p, MUT, sp),
                StmtKind_::FakeRead(p) | StmtKind_::AscribePlace(p, _) => f(p, u8::MAX, sp),
                StmtKind_::StorageLive(l) | StmtKind_::StorageDead(l) | StmtKind_::Ascribe(l, _) => g(l),
                _ => {}
            }
        }
        let sp = bl.term.span;
        match &mut bl.term.kind {
            TermKind::SwitchInt { discr, .. } => op(discr, sp, f),
            TermKind::Call { func, args, dest, .. } => {
                if let Callee::Ptr(o) = func {
                    op(o, sp, f);
                }
                args.iter_mut().for_each(|o| op(o, sp, f));
                f(dest, MUT, sp);
            }
            TermKind::Assert { cond, msg, .. } => {
                op(cond, sp, f);
                if let AssertKind::Bounds { len, index } = msg {
                    op(len, sp, f);
                    op(index, sp, f);
                }
            }
            TermKind::Drop { place, .. } => f(place, MUT, sp),
            _ => {}
        }
    }
}

fn borrow_use(bk: BorrowKind) -> u8 {
    match bk {
        BorrowKind::Shared | BorrowKind::Fake => READ,
        BorrowKind::Unique => UNIQ,
        _ => MUT,
    }
}

/// The capture of a use of `p` (rooted at a stand-in) as `how`, by 1.1's
/// rules: the place cut at the first index, downcast (but of a
/// single-variant enum), raw pointer deref or (by value) reference or Box
/// deref; its kind; and the kind of the use (for
/// the closure's kind).
#[inline(never)]
fn capture_of(s: &mut Sema, b: &Body, p: &Place, how: u8, is_move: bool) -> (Vec<Proj>, u8, u8) {
    let by_value = how == MOVE || is_move;
    let mut t = b.locals[p.local.0 as usize].ty;
    // whether the place can be mutated without a unique borrow (the
    // binding mutable, through no `&`, nor through a `&mut` of an
    // immutable binding: `*r = ..` captures `*r` uniquely)
    let mut mutable = b.locals[p.local.0 as usize].mutable;
    let mut out = Vec::new();
    // (a single-variant enum's downcast is a place too, 1.1.1)
    let mut var = None;
    let mut raw = false;
    // (G128: the first projection out of a type with its own Drop)
    let mut drop_at = None;
    for &x in p.proj.iter() {
        if drop_at.is_none() && matches!(*s.tcx.kind(t), TyKind::Adt(a, _) if s.tcx.adt(a).has_drop) {
            drop_at = Some(out.len());
        }
        t = match (x, s.tcx.kind(t).clone()) {
            (Proj::Deref, TyKind::Ref(m, i)) if !by_value => {
                mutable &= m == Mutbl::Mut;
                i
            }
            // a Box's referent: its binding's mutability
            (Proj::Deref, TyKind::Adt(a, xs)) if !by_value && Some(a) == s.tcx.lang.boxed => xs[0],
            (Proj::Downcast(v), TyKind::Adt(a, _)) if s.tcx.adt(a).kind == AdtKind::Enum && s.tcx.adt(a).variants.len() == 1 => {
                var = Some(v);
                t
            }
            (Proj::Field(n), TyKind::Tuple(ts)) => ts[n as usize],
            (Proj::Field(n), TyKind::Adt(a, args)) if s.tcx.adt(a).kind == AdtKind::Struct || var.is_some() => s.tcx.field_ty(a, &args, var.take().unwrap_or(0), n),
            // (G74, rustc's truncation: `&mut (*p).s` captures `&p`)
            (Proj::Deref, TyKind::RawPtr(..)) => {
                raw = true;
                break;
            }
            _ => break,
        };
        out.push(x);
    }
    // (not cut between a downcast and its field)
    if var.is_some() {
        out.pop();
    }
    // G128: a by-value capture of a non-Copy place stops at a type with
    // its own Drop (rustc's restrict_precision_for_drop_types: no move out
    // of it): a move closure's `f.0` of a Drop `f` captures `f`
    if let Some(k) = drop_at.filter(|&k| by_value && k < out.len() && !s.tcx.is_copy_in(t, s.tcx.func(b.func).copy_params)) {
        out.truncate(k);
    }
    // (cut at a raw pointer's deref, the use only reads the pointer)
    let how = if raw { READ } else { how };
    let kind = match how {
        _ if by_value => MOVE,
        MUT if !mutable => UNIQ,
        k => k,
    };
    (out, kind, how)
}

/// The capture analysis of closure body `b` (its outer variables' stand-ins
/// `roots`): fills the closure's ClosureDef and its body's signature,
/// rewrites the uses to the environment, and drops the stand-ins. The
/// captures, in the environment's order.
#[inline(never)]
fn captures(s: &mut Sema, b: &mut Body, roots: &[(VarId, Local, u32)], ct: &ClosureTy, bf: FnId) -> Vec<Cap> {
    let mut list: Vec<(usize, Place, u8, Sp)> = Vec::new();
    let mut used = READ;
    walk(
        b,
        &mut |p, how, sp| {
            if let Some(r) = roots.iter().position(|x| x.1 == p.local) {
                if how != u8::MAX {
                    list.push((r, p.clone(), how, sp));
                }
            }
        },
        &mut |_| {},
    );
    // min-capture: of a place and one under it, the ancestor, with the
    // stronger kind
    let mut caps: Vec<Cap> = Vec::new();
    for (r, p, how, span) in list {
        let (proj, k, how) = capture_of(s, b, &p, how, ct.is_move);
        used = used.max(how);
        if let Some(c) = caps.iter_mut().find(|c| c.root == r && proj.starts_with(&c.proj)) {
            c.kind = c.kind.max(k);
            continue;
        }
        let mut kind = k;
        let mut at = None;
        let mut i = 0;
        while i < caps.len() {
            if caps[i].root == r && caps[i].proj.starts_with(&proj) {
                kind = kind.max(caps[i].kind);
                at.get_or_insert(i);
                caps.remove(i);
            } else {
                i += 1;
            }
        }
        caps.insert(at.unwrap_or(caps.len()), Cap { root: r, proj, kind, span });
    }
    // the roots in the order of their first mention (rustc's upvar order)
    // (a stable insertion sort: a few captures, and no sort's code)
    for i in 1..caps.len() {
        let mut j = i;
        while j > 0 && roots[caps[j - 1].root].2 > roots[caps[j].root].2 {
            caps.swap(j - 1, j);
            j -= 1;
        }
    }
    let kind = ct.kind.unwrap_or([ClosureKind::Fn, ClosureKind::FnMut, ClosureKind::FnMut, ClosureKind::FnOnce][used as usize]);
    let mut upvars = Vec::new();
    for c in caps.iter() {
        let pl = Place { local: roots[c.root].1, proj: c.proj.clone() };
        let t = crate::sema::mono::place_ty(&mut s.tcx, b, &pl);
        let (ty, ck) = match c.kind {
            MOVE => (t, CaptureKind::ByValue),
            READ => (s.tcx.intern(TyKind::Ref(Mutbl::Not, t)), CaptureKind::Shared),
            UNIQ => (s.tcx.intern(TyKind::Ref(Mutbl::Mut, t)), CaptureKind::Unique),
            _ => (s.tcx.intern(TyKind::Ref(Mutbl::Mut, t)), CaptureKind::Mut),
        };
        upvars.push(Upvar { ty, kind: ck, span: c.span });
    }
    let id = ct.id;
    s.tcx.closures[id.0 as usize] = ClosureDef { parent: s.tcx.closures[id.0 as usize].parent, body: bf, kind, upvars, pending: false };
    let g = s.tcx.func(bf).generics;
    let pargs: Vec<TyId> = (0..g).map(|i| s.tcx.intern(TyKind::Param(i))).collect();
    let env = s.tcx.intern(TyKind::Closure(id, pargs));
    let et = match kind {
        ClosureKind::Fn => s.tcx.intern(TyKind::Ref(Mutbl::Not, env)),
        ClosureKind::FnMut => s.tcx.intern(TyKind::Ref(Mutbl::Mut, env)),
        ClosureKind::FnOnce => env,
    };
    // the uses rewritten: `(*_1).k` (`_1.k` by value), `*` more for a
    // by-reference capture; the reads of uncaptured places go
    for bl in b.blocks.iter_mut() {
        bl.stmts.retain(|st| match &st.kind {
            StmtKind_::FakeRead(p) | StmtKind_::AscribePlace(p, _) => match roots.iter().position(|x| x.1 == p.local) {
                Some(r) => caps.iter().any(|c| c.root == r && p.proj.starts_with(&c.proj)),
                None => true,
            },
            _ => true,
        });
    }
    let once = kind == ClosureKind::FnOnce;
    // the stand-ins' locals go: the rest renumbered
    let mut map: Vec<u32> = Vec::with_capacity(b.locals.len());
    let mut n = 0u32;
    for i in 0..b.locals.len() {
        map.push(n);
        if !roots.iter().any(|x| x.1 .0 as usize == i) {
            n += 1;
        }
    }
    walk(
        b,
        &mut |p, _, _| {
            if let Some(r) = roots.iter().position(|x| x.1 == p.local) {
                if let Some(k) = caps.iter().position(|c| c.root == r && p.proj.starts_with(&c.proj)) {
                    let mut np = Vec::with_capacity(p.proj.len() + 3);
                    if !once {
                        np.push(Proj::Deref);
                    }
                    np.push(Proj::Field(k as u32));
                    if caps[k].kind != MOVE {
                        np.push(Proj::Deref);
                    }
                    np.extend_from_slice(&p.proj[caps[k].proj.len()..]);
                    *p = Place { local: Local(1), proj: np };
                }
            }
            p.local = Local(map[p.local.0 as usize]);
            for x in p.proj.iter_mut() {
                if let Proj::Index(l) = x {
                    *l = Local(map[l.0 as usize]);
                }
            }
        },
        &mut |l| *l = Local(map[l.0 as usize]),
    );
    let mut i = 0;
    b.locals.retain(|_| {
        i += 1;
        !roots.iter().any(|x| x.1 .0 as usize == i - 1)
    });
    b.locals[1].ty = et;
    s.tcx.fns[bf.0 as usize].params[0] = et;
    // an FnOnce body owns its environment: dropped last, at each return
    if once && s.tcx.needs_drop(env) != Some(false) {
        for k in 0..b.blocks.len() {
            if b.blocks[k].term.kind == TermKind::Return {
                let ret = b.blocks.len() as u32;
                let span = b.blocks[k].term.span;
                b.blocks[k].term.kind = TermKind::Drop { place: Place::local(Local(1)), target: Bb(ret) };
                b.blocks.push(Block { stmts: Vec::new(), term: Terminator { kind: TermKind::Return, span } });
            }
        }
    }
    // the signature's lifetimes: the environment's slots (1..=m), `_1`'s
    // reference, then the parameters' and the result's, fresh
    let m = s.slot_count(env);
    let mut refs: Vec<u32> = Vec::new();
    let mut count = m;
    if !once {
        count += 1;
        refs.push(count);
    }
    refs.extend(1..=m);
    let first = count + 1;
    let fd = s.tcx.func(bf);
    let rest: Vec<TyId> = fd.params[1..].iter().copied().chain([fd.ret]).collect();
    for t in rest {
        for _ in 0..s.slot_count(t) {
            count += 1;
            refs.push(count);
        }
    }
    s.tcx.fns[bf.0 as usize].regions = Some(SigRegions { count, refs, elided: (first..=count).collect(), ..SigRegions::default() });
    caps
}

/// `rs.closure_once.N`, the FnOnce shim of an Fn or FnMut closure type
/// `ct` (4.4): `fn(C, A1, .., An) -> O { body(&mut _1 or &_1, args..);
/// drop(_1) }`.
/// G243: of `Box<C>` too (`ct` a Box): FnOnce's vtable slot for closure
/// type C in a `dyn FnOnce`, its receiver the `Box<dyn FnOnce>` (as G139's
/// `self: Box<Self>`), the closure moved out or borrowed, the box freed.
pub fn once_shim(s: &mut Sema, ct: TyId) -> FnId {
    if let Some(f) = super::fmt::cached(s, FnSrc::ClosureOnce(ct)) {
        return f;
    }
    let TyKind::Closure(c, pa) = s.tcx.kind(unboxed(s, ct)).clone() else { unreachable!() };
    let bf = s.tcx.closures[c.0 as usize].body;
    let fd = s.tcx.func(bf);
    let (ps, r) = (fd.params[1..].to_vec(), fd.ret);
    let mut params = alloc::vec![ct];
    params.extend(ps.iter().map(|&t| s.tcx.subst(t, &pa)));
    let ret = s.tcx.subst(r, &pa);
    let name = cat(&["rs.closure_once.", &crate::sema::num(ct.0 as u64)]);
    super::fmt::new_synth(s, &name, params, ret, FnSrc::ClosureOnce(ct))
}

/// The body of `rs.closure_once.N` (`once`: the environment its first
/// argument, dropped after) or of `rs.closure_fn.N` (an empty one) for
/// closure type `ct`.
pub fn build_shim(s: &mut Sema, ast: &Ast, t: &Tables, f: FnId, bt: TyId, once: bool) -> Body {
    let sp = Sp::default();
    let ct = unboxed(s, bt);
    let TyKind::Closure(c, pa) = s.tcx.kind(ct).clone() else { unreachable!() };
    let (bf, kind) = (s.tcx.closures[c.0 as usize].body, s.tcx.closures[c.0 as usize].kind);
    let fd = s.tcx.func(f);
    let (params, ret) = (fd.params.clone(), fd.ret);
    let mut b = B::new(s, ast, t, f, FileId(0), sp, ret);
    let args: Vec<Local> = params.iter().enumerate().map(|(i, &t)| b.new_local(t, LocalKind::Arg, once && i == 0, None, sp)).collect();
    b.body.arg_count = params.len() as u32;
    let env = if once { args[0] } else { b.rv_temp(Rvalue::Aggregate(AggKind::Closure(c, pa.clone()), Vec::new()), ct, sp) };
    // (G243: the closure is `*_1` of a Box)
    let cp = if bt != ct { proj(&Place::local(env), Proj::Deref) } else { Place::local(env) };
    let mut ops = alloc::vec![if kind == ClosureKind::FnOnce {
        b.use_place_sp(cp, ct, sp)
    } else {
        let (m, bk) = if kind == ClosureKind::Fn { (Mutbl::Not, BorrowKind::Shared) } else { (Mutbl::Mut, BorrowKind::Mut) };
        let rt = b.ty(TyKind::Ref(m, ct));
        Operand::Move(Place::local(b.rv_temp(Rvalue::Ref(bk, cp), rt, sp)))
    }];
    ops.extend(args[once as usize..].iter().map(|&l| Operand::Move(Place::local(l))));
    let callee = b.s.callee(bf, pa);
    b.call_into(callee, ops, Place::local(RETURN_PLACE), false, sp);
    if once {
        b.drop_place(Place::local(env), sp);
    }
    b.term(TermKind::Return, sp);
    b.finish()
}

/// `ct`, or the T of a `Box<T>`.
fn unboxed(s: &Sema, ct: TyId) -> TyId {
    match s.tcx.kind(ct) {
        TyKind::Adt(a, xs) if Some(*a) == s.lang_box => xs[0],
        _ => ct,
    }
}

/// G80: `rs.closure_fn.N`, non-capturing closure type `ct` (at its
/// parent's parameters) as a fn: `fn(A1, .., An) -> O { body(&C {}, args..) }`.
pub fn closure_fn(s: &mut Sema, ct: TyId, params: Vec<TyId>, ret: TyId) -> FnId {
    if let Some(f) = super::fmt::cached(s, FnSrc::ClosureFn(ct)) {
        return f;
    }
    let TyKind::Closure(_, pa) = s.tcx.kind(ct) else { unreachable!() };
    let g = pa.len() as u32;
    let f = super::fmt::new_synth(s, "rs.closure_fn", params, ret, FnSrc::ClosureFn(ct));
    s.tcx.fns[f.0 as usize].generics = g;
    f
}

/// G3a: `IntoIterator::into_iter` of array type `ty` (`[T; N]`, `&[T;
/// N]`, `&mut [T; N]`), `rs.arr_iter.N`: its equivalent's
/// (Sema::array_iter) at T, whose IntoIter it returns. None without std.
#[inline(never)]
pub fn array_iter_fn(s: &mut Sema, ty: TyId) -> Option<FnId> {
    if let Some(f) = super::fmt::cached(s, FnSrc::ArrayIter(ty)) {
        return Some(f);
    }
    let (tr, e) = (s.iter_lang[2]?, s.array_iter(ty)?);
    let ret = s.project(e, tr, &[], 1, &[])?;
    // (`rs.arr_iter`, `rs.arr_iter.1`, ..: unique_symbol numbers them)
    let f = super::fmt::new_synth(s, "rs.arr_iter", alloc::vec![ty], ret, FnSrc::ArrayIter(ty));
    // the result's slots are the input's, in order (G73): `&'1 [T; N]` to
    // `Iter<'1, T>` (Iter's lifetime the `&`'s, then T's), `[T; N]` to
    // `IntoIter<T>` (T's), as rs.eq.N shares Self's
    if let Some(r) = s.tcx.fns[f.0 as usize].regions.as_mut() {
        let n = r.refs.len() / 2;
        if r.refs.len() == 2 * n {
            let (inp, out) = r.refs.split_at_mut(n);
            out.copy_from_slice(inp);
        }
    }
    Some(f)
}

/// `rs.arr_iter.N`'s body: by value, `vec::__from_array(&a as *const T,
/// N)` (the array moved out, not dropped); by reference, the unsized
/// `&[T]` (`&mut [T]`); then its into_iter.
#[inline(never)]
pub fn build_array_iter(s: &mut Sema, ast: &Ast, t: &Tables, f: FnId, ty: TyId) -> Body {
    let sp = Sp::default();
    let ret = s.tcx.func(f).ret;
    let e = s.array_iter(ty).unwrap_or(ty);
    let tr = s.iter_lang[2].unwrap_or(0);
    let item = s.project(e, tr, &[], 0, &[]).unwrap_or(ret);
    let decl = FnId(s.iter_lang[3].unwrap_or(0));
    let mut b = B::new(s, ast, t, f, FileId(0), sp, ret);
    let a = b.new_local(ty, LocalKind::Arg, false, None, sp);
    b.body.arg_count = 1;
    let recv = match *b.s.tcx.kind(ty) {
        TyKind::Array(el, n) => {
            let (rt, pt) = (b.ty(TyKind::Ref(Mutbl::Not, ty)), b.ty(TyKind::RawPtr(Mutbl::Not, el)));
            let r = b.rv_temp(Rvalue::Ref(BorrowKind::Shared, Place::local(a)), rt, sp);
            let p = b.rv_temp(Rvalue::Cast(CastKind::PtrToPtr, Operand::Move(Place::local(r)), pt), pt, sp);
            let usz = b.s.p.usize_;
            let v = b.temp(e, sp);
            if let Some(crate::sema::Def::Fn(fa)) = b.s.std_item(b"vec", b"__from_array", crate::sema::Ns::Value) {
                let callee = b.s.callee(fa, alloc::vec![el]);
                let n = b.c_int(usz, n as u64);
                b.call_into(callee, alloc::vec![Operand::Move(Place::local(p)), n], Place::local(v), false, sp);
            }
            v
        }
        _ => b.rv_temp(Rvalue::Cast(CastKind::Unsize, Operand::Move(Place::local(a)), e), e, sp),
    };
    let callee = b.s.callee(decl, alloc::vec![e, item, ret]);
    b.call_into(callee, alloc::vec![Operand::Move(Place::local(recv))], Place::local(RETURN_PLACE), false, sp);
    b.term(TermKind::Return, sp);
    b.finish()
}
