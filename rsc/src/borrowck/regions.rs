//! Regions (plan 5.2 items 1, 2, 4, 7): renumbering, outlives constraints,
//! region values as point sets, and the universal-region check.
//!
//! Region ids: 0 is `'static`; 1..univ are the body's universal regions
//! (its signature's lifetimes); then one per reference slot of each local,
//! one per borrow (its loan region), and one per lifetime of each call's
//! instantiated signature.
//!
//! A region's value is a set of points plus, for each universal region
//! `u`, an end marker `end(u)` meaning "outlives `u`". Values start from
//! liveness (a region holds the points where a local whose type mentions
//! it is live), each loan region holds its own point, and each universal
//! region holds every point and its own end marker. Constraints `a: b`
//! (a ⊇ b) make a region's value the union of the starting values of all
//! regions reachable from it (`solve`).

use alloc::vec;
use alloc::vec::Vec;

use super::bitset::{words, BitMatrix, BitSet};
use super::dataflow::{self, Cfg};
use super::liveness::Liveness;
use super::places::{self, relate, Rty, Src, Variance, NONE, STATIC};
use super::{Config, Cx, Report, UNCHECKED_SIG, UNCHECKED_TYPE};
use crate::ir::{AggKind, Body, BorrowKind, Callee, Local, Operand, Place, Proj, Rvalue, StmtKind, TermKind};
use crate::ty::{Tcx, TyKind};

fn slots_of(tcx: &Tcx, sig_tys: &[crate::ty::TyId]) -> u32 {
    sig_tys.iter().map(|&t| places::nregions(tcx, t)).sum()
}

/// Give every local's references their regions.
pub fn renumber<'a>(tcx: &'a Tcx, body: &'a Body, use_sigs: bool, rep: &mut Report) -> Cx<'a> {
    let mut cx = Cx {
        tcx,
        body,
        cfg: Cfg::new(body),
        use_sigs,
        local_rty: Vec::with_capacity(body.locals.len()),
        pool: Vec::new(),
        univ: 1,
        own_sig: false,
        ret_univ: Vec::new(),
        nregions: 1,
    };
    let fd = tcx.fns.get(body.func.0 as usize);
    let sig = cx.sig(body.func).filter(|s| {
        fd.is_some_and(|fd| {
            let n = slots_of(tcx, &fd.params) + places::nregions(tcx, fd.ret);
            n as usize == s.refs.len()
                && fd.params.len() == body.arg_count as usize
                && s.refs.iter().all(|&l| l <= s.count)
        })
    });
    if let (Some(sig), Some(fd)) = (sig, fd) {
        // The universal regions are the lifetimes themselves.
        cx.own_sig = true;
        cx.univ = 1 + sig.count;
        cx.pool.extend(sig.refs.iter().copied());
        let mut off = 0;
        for i in 0..=body.arg_count as usize {
            let l = &body.locals[i];
            let sty = if i == 0 { fd.ret } else { fd.params[i - 1] };
            let off_i = if i == 0 { slots_of(tcx, &fd.params) } else { off };
            if i > 0 {
                off += places::nregions(tcx, sty);
            }
            if sty == l.ty {
                cx.local_rty.push(Rty { ty: l.ty, src: Src::Pool(0), off: off_i });
            } else {
                // The local's type doesn't match the signature: give it
                // fresh universal regions of its own, unrelated.
                let n = places::nregions(tcx, l.ty);
                cx.local_rty.push(Rty { ty: l.ty, src: Src::Pool(cx.pool.len() as u32), off: 0 });
                for _ in 0..n {
                    cx.pool.push(cx.univ);
                    cx.univ += 1;
                }
            }
        }
        for &r in &sig.refs[slots_of(tcx, &fd.params) as usize..] {
            cx.ret_univ.push(r);
        }
    } else {
        // Unknown lifetimes: each reference in the arguments and the return
        // type is a universal region of its own, and none is known to
        // outlive another, so relations between them aren't checked.
        let mut any = false;
        for i in 0..=body.arg_count as usize {
            let l = &body.locals[i];
            let n = places::nregions(tcx, l.ty);
            any |= n > 0;
            cx.local_rty.push(Rty { ty: l.ty, src: Src::Vars(cx.univ), off: 0 });
            if i == 0 {
                cx.ret_univ.extend(cx.univ..cx.univ + n);
            }
            cx.univ += n;
        }
        if any {
            rep.unchecked(UNCHECKED_SIG, body.span, "unchecked: signature lifetimes unknown; relations between them not checked");
        }
    }
    cx.nregions = cx.univ;
    for l in &body.locals[body.arg_count as usize + 1..] {
        let n = places::nregions(tcx, l.ty);
        cx.local_rty.push(Rty { ty: l.ty, src: Src::Vars(cx.nregions), off: 0 });
        cx.nregions += n;
    }
    cx
}

#[derive(Clone, Debug)]
pub struct Loan {
    pub place: Place,
    pub kind: BorrowKind,
    pub region: u32,
    pub point: u32,
    /// The local the reference is stored in (for a two-phase borrow, its
    /// uses are the activations).
    pub dest: Option<Local>,
    /// Behind a shared reference or a raw pointer: such a loan never
    /// conflicts (rustc's `ignore_borrow`), but its region still counts.
    pub ignored: bool,
}

pub struct Constraints {
    pub cons: Vec<(u32, u32)>,
    pub loans: Vec<Loan>,
}

struct Gen<'x, 'a> {
    cx: &'x mut Cx<'a>,
    rep: &'x mut Report,
    out: Constraints,
    /// Temporaries rustc would promote to a `'static` constant.
    promoted: BitSet,
}

fn is_const(o: &Operand) -> bool {
    matches!(o, Operand::Const(_))
}

/// Temporaries assigned once, from constants only (`&5`, `&[1, 2]`,
/// `&(1 + 2)`): rustc promotes a shared borrow of one to a `'static`
/// constant, so such a loan never conflicts and never dies. A permissive
/// stand-in for promotion, in case sema leaves it to borrowck.
fn promotable(cx: &Cx) -> BitSet {
    let body = cx.body;
    let n = body.locals.len();
    let mut once = BitSet::new(n);
    let mut bad = BitSet::new(n);
    for b in &body.blocks {
        for st in &b.stmts {
            if let StmtKind::Assign(p, rv) = &st.kind {
                let l = p.local.0 as usize;
                let consts = match rv {
                    Rvalue::Use(o) | Rvalue::Repeat(o, _) | Rvalue::UnOp(_, o) | Rvalue::Cast(_, o, _) => is_const(o),
                    Rvalue::BinOp(_, a, c) | Rvalue::CheckedBinOp(_, a, c) => is_const(a) && is_const(c),
                    Rvalue::Aggregate(_, os) => os.iter().all(is_const),
                    _ => false,
                };
                if !p.proj.is_empty() || !consts || once.contains(l) {
                    bad.insert(l);
                }
                once.insert(l);
            }
        }
        if let TermKind::Call { dest, .. } = &b.term.kind {
            bad.insert(dest.local.0 as usize);
        }
    }
    for (i, d) in body.locals.iter().enumerate() {
        if d.kind != crate::ir::LocalKind::Temp || !cx.tcx.is_copy(d.ty) {
            bad.insert(i);
        }
    }
    once.subtract(&bad);
    once
}

impl Gen<'_, '_> {
    fn rel(&mut self, a: Option<Rty>, b: Option<Rty>, v: Variance) {
        let (Some(a), Some(b)) = (a, b) else {
            return;
        };
        let cons = &mut self.out.cons;
        relate(self.cx.tcx, &self.cx.pool, a, b, v, &mut |x, y| cons.push((x, y)));
    }
    fn pty(&mut self, p: &Place) -> Option<Rty> {
        let r = self.cx.place_ty(p).map(|pt| pt.r);
        if r.is_none() {
            self.rep.unchecked(UNCHECKED_TYPE, self.cx.body.span, "unchecked: a place of a type borrowck can't follow");
        }
        r
    }
    fn oty(&mut self, o: &Operand) -> Option<Rty> {
        match o {
            Operand::Copy(p) | Operand::Move(p) => self.pty(p),
            // Constants have only 'static regions: nothing to add.
            Operand::Const(_) => None,
        }
    }

    fn borrow(&mut self, point: u32, dest: &Place, k: BorrowKind, q: &Place) {
        let tcx = self.cx.tcx;
        let region = self.cx.nregions;
        self.cx.nregions += 1;
        let d = self.pty(dest);
        let qt = self.pty(q);
        if let Some(d) = d {
            if let TyKind::Ref(_, x) = tcx.kind(d.ty) {
                let dr = d.region(&self.cx.pool, 0);
                if dr != NONE {
                    self.out.cons.push((region, dr));
                }
                let inner = Rty { ty: *x, src: d.src, off: d.off + 1 };
                let v = if k == BorrowKind::Shared { Variance::Co } else { Variance::Inv };
                self.rel(qt, Some(inner), v);
            }
        }
        // Reborrow constraints: each `&'q mut` dereferenced on the way
        // outlives the loan; a `&'q` ends the walk (plan 5.2 item 2).
        let base = self.cx.local_rty[q.local.0 as usize];
        let mut ignored = false;
        let mut found = Vec::new();
        places::deref_kinds(tcx, base, &q.proj, |i, k, pt| {
            match k {
                TyKind::Ref(m, _) => {
                    found.push((i, pt.r.region(&self.cx.pool, 0), *m));
                }
                _ => {
                    found.push((i, NONE, crate::ty::Mutbl::Not));
                }
            }
            true
        });
        for &(_, r, m) in found.iter().rev() {
            if r != NONE && r != region {
                self.out.cons.push((r, region));
            }
            if m == crate::ty::Mutbl::Not {
                ignored = true;
                break;
            }
        }
        if qt.is_none() && q.proj.contains(&Proj::Deref) {
            ignored = true;
        }
        if k == BorrowKind::Shared && q.proj.is_empty() && self.promoted.contains(q.local.0 as usize) {
            ignored = true;
        }
        let dest_local = if dest.proj.is_empty() { Some(dest.local) } else { None };
        self.out.loans.push(Loan { place: q.clone(), kind: k, region, point, dest: dest_local, ignored });
    }

    fn assign(&mut self, point: u32, p: &Place, rv: &Rvalue) {
        let tcx = self.cx.tcx;
        match rv {
            Rvalue::Use(o) | Rvalue::Cast(_, o, _) => {
                let (a, b) = (self.oty(o), self.pty(p));
                self.rel(a, b, Variance::Co);
            }
            Rvalue::Ref(k, q) | Rvalue::Subslice(k, q, _, _) => self.borrow(point, p, *k, q),
            Rvalue::Repeat(o, _) => {
                let d = self.pty(p);
                if let Some(d) = d {
                    if let TyKind::Array(x, _) = tcx.kind(d.ty) {
                        let a = self.oty(o);
                        self.rel(a, Some(Rty { ty: *x, src: d.src, off: d.off }), Variance::Co);
                    }
                }
            }
            Rvalue::Aggregate(kind, ops) => {
                let Some(d) = self.pty(p) else {
                    return;
                };
                let pt = places::PlaceTy {
                    r: d,
                    variant: match kind {
                        AggKind::Adt(_, v, _) => Some(*v),
                        _ => None,
                    },
                };
                for (i, o) in ops.iter().enumerate() {
                    let f = match kind {
                        AggKind::Array(_) => places::project(tcx, pt, Proj::Index(Local(0))),
                        _ => places::project(tcx, pt, Proj::Field(i as u32)),
                    };
                    let a = self.oty(o);
                    self.rel(a, f.map(|f| f.r), Variance::Co);
                }
            }
            _ => {}
        }
    }

    fn call(&mut self, func: &Callee, args: &[Operand], dest: &Place) {
        let tcx = self.cx.tcx;
        let Callee::Fn(f) = func else {
            // Fn pointer types have no region slots: nothing is related.
            return;
        };
        let Some(fd) = tcx.fns.get(f.0 as usize) else {
            return;
        };
        let nparams = slots_of(tcx, &fd.params);
        let nslots = nparams + places::nregions(tcx, fd.ret);
        if nslots == 0 {
            return;
        }
        let Some(sig) = self.cx.sig(*f).filter(|s| s.refs.len() == nslots as usize && s.refs.iter().all(|&l| l <= s.count))
        else {
            self.rep.unchecked(UNCHECKED_SIG, self.cx.body.span, "unchecked: a call to a function whose signature lifetimes are unknown");
            return;
        };
        // Instantiate the signature's lifetimes with fresh regions.
        let base = self.cx.nregions;
        self.cx.nregions += sig.count;
        let start = self.cx.pool.len() as u32;
        for &l in &sig.refs {
            self.cx.pool.push(if l == 0 { STATIC } else { base + l - 1 });
        }
        let mut off = 0;
        for (i, &pty) in fd.params.iter().enumerate() {
            let prm = Rty { ty: pty, src: Src::Pool(start), off };
            off += places::nregions(tcx, pty);
            if let Some(o) = args.get(i) {
                let a = self.oty(o);
                self.rel(a, Some(prm), Variance::Co);
            }
        }
        let ret = Rty { ty: fd.ret, src: Src::Pool(start), off: nparams };
        let d = self.pty(dest);
        self.rel(Some(ret), d, Variance::Co);
    }
}

/// Collect the outlives constraints and the loans of a body.
pub fn constraints(cx: &mut Cx, rep: &mut Report) -> Constraints {
    let promoted = promotable(cx);
    let mut g = Gen { cx, rep, out: Constraints { cons: Vec::new(), loans: Vec::new() }, promoted };
    let body = g.cx.body;
    for (bb, b) in body.blocks.iter().enumerate() {
        for (idx, s) in b.stmts.iter().enumerate() {
            if let StmtKind::Assign(p, rv) = &s.kind {
                let point = g.cx.cfg.point(bb, idx) as u32;
                g.assign(point, p, rv);
            }
        }
        if let TermKind::Call { func, args, dest, .. } = &b.term.kind {
            g.call(func, args, dest);
        }
    }
    g.out
}

/// Solved region values, for the regions borrowck asks about: each loan's
/// (which points it holds, which universal regions it outlives) and each
/// universal region's (which others it outlives).
///
/// A region's value is the union of the starting values of every region
/// reachable from it along `sup -> sub` constraint edges (that is what the
/// fixpoint of `a ⊇ b` computes). Only loan values are materialized, so
/// memory is loans × points, not regions × points: a local's liveness is
/// added to the loans that reach one of its regions while walking the
/// liveness results once.
pub struct Values {
    /// Row i: loan i's points, then one end marker per universal region.
    pub m: BitMatrix,
    pub points: usize,
    /// `univ[a]` holds b when universal a must outlive universal b.
    pub univ: BitMatrix,
    /// Each loan's point.
    pub issue: Vec<u32>,
}

impl Values {
    #[inline]
    pub fn contains(&self, loan: usize, p: usize) -> bool {
        self.m.contains(loan, p)
    }
    #[inline]
    pub fn outlives_univ(&self, loan: usize, u: u32) -> bool {
        self.m.contains(loan, self.points + u as usize)
    }
}

/// Bytes `solve` needs: the loan values plus the reach sets of the locals
/// that have regions.
pub fn value_bytes(cx: &Cx, nloans: usize) -> usize {
    let with_regions = cx.local_rty.iter().filter(|r| places::nregions(cx.tcx, r.ty) > 0).count();
    nloans * words(cx.cfg.points() + cx.univ as usize) * 4 + with_regions * words(nloans) * 4
}

struct Graph {
    off: Vec<u32>,
    adj: Vec<u32>,
}

impl Graph {
    fn new(n: usize, cons: &[(u32, u32)]) -> Graph {
        let mut off = vec![0u32; n + 1];
        for &(a, _) in cons {
            off[a as usize + 1] += 1;
        }
        for i in 0..n {
            off[i + 1] += off[i];
        }
        let mut adj = vec![0u32; cons.len()];
        let mut fill = off.clone();
        for &(a, b) in cons {
            adj[fill[a as usize] as usize] = b;
            fill[a as usize] += 1;
        }
        Graph { off, adj }
    }
    /// Every region reachable from `from` (itself included), once each.
    fn reach(&self, from: u32, stamp: &mut [u32], mark: u32, stack: &mut Vec<u32>, mut f: impl FnMut(u32)) {
        stack.clear();
        stack.push(from);
        stamp[from as usize] = mark;
        while let Some(r) = stack.pop() {
            f(r);
            let r = r as usize;
            for &w in &self.adj[self.off[r] as usize..self.off[r + 1] as usize] {
                if stamp[w as usize] != mark {
                    stamp[w as usize] = mark;
                    stack.push(w);
                }
            }
        }
    }
    fn bytes(&self) -> usize {
        (self.off.len() + self.adj.len()) * 4
    }
}

pub fn solve(cx: &Cx, c: &Constraints, cfg: &Config, rep: &mut Report) -> Option<Values> {
    let points = cx.cfg.points();
    let univ = cx.univ as usize;
    let nr = cx.nregions as usize;
    let nl = c.loans.len();
    let bytes = value_bytes(cx, nl);
    rep.stats.region_bytes = bytes;
    if bytes > cfg.max_region_bytes {
        rep.warn(cx.body.span, "function too large for borrow checking; accepted unchecked");
        return None;
    }
    // What each region is: a local's (its owner), a loan's, or neither.
    const NOTHING: u32 = u32::MAX;
    let mut owner = vec![NOTHING; nr];
    let mut lrow = vec![NOTHING; cx.local_rty.len()];
    let mut nrows = 0u32;
    for (l, r) in cx.local_rty.iter().enumerate() {
        let n = places::nregions(cx.tcx, r.ty);
        if n == 0 {
            continue;
        }
        lrow[l] = nrows;
        nrows += 1;
        if let Src::Vars(base) = r.src {
            for k in base + r.off..base + r.off + n {
                if k as usize >= univ {
                    owner[k as usize] = l as u32;
                }
            }
        }
    }
    let mut loan_of = vec![NOTHING; nr];
    for (i, l) in c.loans.iter().enumerate() {
        loan_of[l.region as usize] = i as u32;
    }
    let g = Graph::new(nr, &c.cons);
    let mut reach = BitMatrix::new(nrows as usize, nl);
    let mut m = BitMatrix::new(nl, points + univ);
    let mut stamp = vec![0u32; nr];
    let mut stack = Vec::new();
    for (i, l) in c.loans.iter().enumerate() {
        g.reach(l.region, &mut stamp, i as u32 + 1, &mut stack, |r| {
            let ru = r as usize;
            if ru < univ {
                m.insert_range(i, 0, points);
                m.insert(i, points + ru);
            } else if owner[ru] != NOTHING {
                reach.insert(lrow[owner[ru] as usize] as usize, i);
            } else if loan_of[ru] != NOTHING {
                m.insert(i, c.loans[loan_of[ru] as usize].point as usize);
            }
        });
    }
    let mut uv = BitMatrix::new(univ, univ);
    for u in 0..univ {
        let mark = (nl + 1 + u) as u32;
        g.reach(u as u32, &mut stamp, mark, &mut stack, |r| {
            if (r as usize) < univ {
                uv.insert(u, r as usize);
            }
        });
    }
    rep.stats.note_bytes(bytes + g.bytes() + nr * 12);
    drop((g, stamp, owner, loan_of));
    // Liveness: a loan holds the points where a local with a region it
    // reaches is live (on entry).
    let body = cx.body;
    let lv = Liveness { n: body.locals.len() };
    rep.stats.note_bytes(bytes + dataflow::flow_bytes(body.blocks.len(), lv.n));
    // Only locals with a region some loan reaches matter here: usually few.
    let useful: Vec<u32> = (0..lrow.len())
        .filter(|&l| lrow[l] != NOTHING && reach.row(lrow[l] as usize).iter().any(|&w| w != 0))
        .map(|l| l as u32)
        .collect();
    if !useful.is_empty() {
        let res = dataflow::iterate(&lv, body, &cx.cfg);
        let mut st = BitSet::new(lv.n);
        for bb in 0..body.blocks.len() {
            dataflow::visit_backward(&lv, body, &res, bb, &mut st, |idx, live| {
                let p = cx.cfg.point(bb, idx);
                for &l in &useful {
                    if !live.contains(l as usize) {
                        continue;
                    }
                    let row = lrow[l as usize];
                    for (w, &bits) in reach.row(row as usize).iter().enumerate() {
                        let mut b = bits;
                        while b != 0 {
                            let i = w * 32 + b.trailing_zeros() as usize;
                            b &= b - 1;
                            m.insert(i, p);
                        }
                    }
                }
            });
        }
    }
    let issue = c.loans.iter().map(|l| l.point).collect();
    Some(Values { m, points, univ: uv, issue })
}

/// Where each loan goes out of scope, from its value: like rustc's
/// `precompute_borrows_out_of_scope`, a walk of the CFG from the borrow
/// that stops at the first point on each path outside the loan's region.
/// With these, the loan value matrix can be freed before the loans
/// dataflow runs.
pub struct Scopes {
    /// (point, loan): the loan leaves scope on entry to the point. Sorted.
    pub exits: Vec<(u32, u32)>,
    /// Loans whose region outlives a universal region of the return type
    /// (an error on such a loan's local dying is E0515).
    pub to_ret: BitSet,
}

pub fn scopes(cx: &Cx, v: &Values, nloans: usize) -> Scopes {
    let body = cx.body;
    let mut exits = Vec::new();
    let mut to_ret = BitSet::new(nloans);
    let mut stamp = vec![0u32; cx.cfg.points()];
    let mut stack: Vec<(u32, u32)> = Vec::new();
    for i in 0..nloans {
        if cx.ret_univ.iter().any(|&u| v.outlives_univ(i, u)) {
            to_ret.insert(i);
        }
        let mark = i as u32 + 1;
        // Start from the successors of the borrow's own point.
        let start = v.issue[i] as usize;
        let (bb, idx) = cx.cfg.locate(start);
        stack.clear();
        push_succs(body, bb, idx, &mut stack);
        while let Some((b, x)) = stack.pop() {
            let p = cx.cfg.point(b as usize, x as usize);
            if stamp[p] == mark {
                continue;
            }
            stamp[p] = mark;
            if !v.contains(i, p) {
                exits.push((p as u32, i as u32));
                continue;
            }
            push_succs(body, b as usize, x as usize, &mut stack);
        }
    }
    exits.sort_unstable();
    Scopes { exits, to_ret }
}

fn push_succs(body: &Body, bb: usize, idx: usize, stack: &mut Vec<(u32, u32)>) {
    let b = &body.blocks[bb];
    if idx < b.stmts.len() {
        stack.push((bb as u32, idx as u32 + 1));
    } else {
        dataflow::for_each_succ(&b.term, |s| stack.push((s as u32, 0)));
    }
}

/// Plan 5.2 item 7: a universal region may outlive another only if a
/// declared or implied bound says so.
pub fn check_universal(cx: &Cx, v: &Values, rep: &mut Report) {
    if !cx.own_sig {
        return;
    }
    let u = cx.univ as usize;
    let mut known = BitMatrix::new(u, u);
    for a in 0..u {
        known.insert(a, a);
        known.insert(STATIC as usize, a);
    }
    let sig = cx.sig(cx.body.func).unwrap();
    for &(a, b) in &sig.bounds {
        if (a as usize) < u && (b as usize) < u {
            known.insert(a as usize, b as usize);
        }
    }
    // Implied bounds: `&'a T` in a parameter implies T's regions outlive 'a.
    let tcx = cx.tcx;
    for i in 1..=cx.body.arg_count as usize {
        implied(tcx, &cx.pool, cx.local_rty[i], &mut known, cx.univ);
    }
    implied(tcx, &cx.pool, cx.local_rty[0], &mut known, cx.univ);
    // Transitive closure (u is small).
    for k in 0..u {
        for a in 0..u {
            if known.contains(a, k) {
                known.union_rows(k, a);
            }
        }
    }
    for a in 1..u as u32 {
        for b in 0..u as u32 {
            if a != b && v.univ.contains(a as usize, b as usize) && !known.contains(a as usize, b as usize) {
                rep.err_nocode(cx.body.span, "lifetime may not live long enough");
            }
        }
    }
}

fn implied(tcx: &Tcx, pool: &[u32], t: Rty, known: &mut BitMatrix, u: u32) {
    match tcx.kind(t.ty) {
        TyKind::Ref(_, x) => {
            let r = t.region(pool, 0);
            let inner = Rty { ty: *x, src: t.src, off: t.off + 1 };
            if r < u {
                places::each_region(tcx, pool, inner, &mut |s| {
                    if s < u {
                        known.insert(s as usize, r as usize);
                    }
                });
            }
            implied(tcx, pool, inner, known, u);
        }
        TyKind::Tuple(ts) | TyKind::Adt(_, ts) => {
            let mut off = t.off;
            for &x in ts {
                implied(tcx, pool, Rty { ty: x, src: t.src, off }, known, u);
                off += places::nregions(tcx, x);
            }
        }
        TyKind::Array(x, _) | TyKind::Slice(x) | TyKind::RawPtr(_, x) => {
            implied(tcx, pool, Rty { ty: *x, src: t.src, off: t.off }, known, u)
        }
        _ => {}
    }
}
