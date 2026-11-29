//! Loans in scope and access checks (plan 5.2 items 5, 6, 8).
//!
//! A forward analysis over 2 × loans bits: bit `i` is "loan i is in
//! scope", bit `n + i` is "two-phase loan i is reserved but not yet
//! activated". A loan comes into scope at its borrow and leaves it at the
//! first point outside its region, when its place is overwritten, or at
//! the `StorageDead` of its local. At each access, every in-scope loan
//! whose place overlaps is checked (rustc's `check_access_for_conflict`).

use alloc::vec::Vec;

use super::bitset::BitSet;
use super::dataflow::{self, Analysis, Sink};
use super::liveness::Events;
use super::places::{self, conflicts, overwrites, Depth};
use super::regions::{self, Loan, Scopes};
use super::{Config, Cx, Report};
use crate::ir::{Body, BorrowKind, Callee, Local, LocalKind, Operand, Place, Proj, Rvalue, StmtKind, TermKind};
use crate::syntax::ast::Sp;

struct Loans<'a, 'c> {
    cx: &'a Cx<'c>,
    /// The constraints, for `later_use` (on an error).
    c: &'a regions::Constraints<'c>,
    loans: &'a [Loan<'c>],
    scopes: &'a Scopes,
    /// Two-phase activations: (point, loan), sorted by point.
    acts: &'a [(u32, u32)],
    /// The loans of each local's places: `by_local[off[l]..off[l + 1]]`.
    off: Vec<u32>,
    by_local: Vec<u32>,
    /// The points with an exit or an activation (the rest skip the
    /// searches for them).
    marked: BitSet,
    /// The blocks that issue a loan.
    issuing: BitSet,
    /// The drops (for the label of an error a drop causes).
    drops: &'a [super::moves::DropSite],
}

impl Loans<'_, '_> {
    #[inline(always)]
    fn n(&self) -> usize {
        self.loans.len()
    }
    /// The loan issued at point `p`, if any (loans are in point order).
    #[inline(always)]
    fn issued_at(&self, p: u32) -> Option<usize> {
        self.loans.binary_search_by_key(&p, |l| l.point).ok()
    }
    #[inline(always)]
    fn acts_at(&self, p: u32) -> &[(u32, u32)] {
        let lo = self.acts.partition_point(|a| a.0 < p);
        let hi = self.acts.partition_point(|a| a.0 <= p);
        &self.acts[lo..hi]
    }
    #[inline(always)]
    fn kill_overwritten<S: Sink>(&self, p: &Place, s: &mut S) {
        let n = self.n();
        let l = p.local.0 as usize;
        for &i in &self.by_local[self.off[l] as usize..self.off[l + 1] as usize] {
            let i = i as usize;
            if overwrites(&self.loans[i].place, p) {
                s.kill(i);
                s.kill(n + i);
            }
        }
    }
}

impl Analysis for Loans<'_, '_> {
    const BACKWARD: bool = false;
    fn domain(&self) -> usize {
        2 * self.n()
    }
    fn quiet(&self, bb: usize) -> bool {
        !self.issuing.contains(bb)
    }
    fn before<S: Sink>(&self, _body: &Body, bb: usize, idx: usize, s: &mut S) {
        let p = self.cx.cfg.point(bb, idx) as u32;
        if !self.marked.contains(p as usize) {
            return;
        }
        let n = self.n();
        let ex = &self.scopes.exits;
        let lo = ex.partition_point(|e| e.0 < p);
        for &(q, i) in &ex[lo..] {
            if q != p {
                break;
            }
            s.kill(i as usize);
            s.kill(n + i as usize);
        }
    }
    fn effect<S: Sink>(&self, body: &Body, bb: usize, idx: usize, s: &mut S) {
        let p = self.cx.cfg.point(bb, idx) as u32;
        let n = self.n();
        if self.marked.contains(p as usize) {
            for &(_, i) in self.acts_at(p) {
                s.kill(n + i as usize);
            }
        }
        let b = &body.blocks[bb];
        if idx < b.stmts.len() {
            match &b.stmts[idx].kind {
                StmtKind::Assign(place, rv) => {
                    self.kill_overwritten(place, s);
                    if let Rvalue::Ref(k, _) | Rvalue::Subslice(k, _, _, _) = rv {
                        if let Some(i) = self.issued_at(p) {
                            s.gen(i);
                            if *k == BorrowKind::TwoPhaseMut {
                                s.gen(n + i);
                            }
                        }
                    }
                }
                StmtKind::StorageDead(l) => self.kill_overwritten(&Place::local(*l), s),
                _ => {}
            }
        } else if let TermKind::Call { dest, .. } = &b.term.kind {
            self.kill_overwritten(dest, s);
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Access {
    ReadCopy,
    ReadBorrow,
    /// A two-phase `&mut` before its activation reads like a shared borrow.
    Reservation,
    MutBorrow,
    Activation,
    Mutate,
    Move,
    /// StorageDead, Drop, and leaving the function.
    Dead,
}

struct Checker<'a, 'c> {
    la: &'a Loans<'a, 'c>,
    rep: &'a mut Report,
    /// The point being checked.
    at: usize,
    /// (place, span) pairs an access error was reported for: no second
    /// one there (rustc's `access_place_error_reported`; `x += 1` reads
    /// and writes `x` at one span). Not kept for a place with a field of a
    /// type with regions (`*y.p`, `*t.0`): in rustc's renumbered MIR each
    /// occurrence of such a place has its own field type (fresh regions),
    /// so two accesses never match and both are reported.
    reported: Vec<(Place, Sp)>,
}

impl Checker<'_, '_> {
    fn access(&mut self, s: &BitSet, place: &Place, depth: Depth, acc: Access, sp: Sp, skip: Option<usize>) {
        if !self.reported.is_empty() && self.reported.iter().any(|(p, at)| *at == sp && p == place) {
            return;
        }
        let before = self.rep.diags.len();
        self.access_inner(s, place, depth, acc, sp, skip);
        if self.rep.diags.len() != before && !self.region_field(place) {
            self.reported.push((place.clone(), sp));
        }
    }

    /// Whether `place` projects a field whose type has regions.
    fn region_field(&self, place: &Place) -> bool {
        let cx = self.la.cx;
        let mut pt = places::PlaceTy { r: cx.local_rty[place.local.0 as usize], variant: None };
        for &e in &place.proj {
            let Some(n) = places::project(cx.tcx, pt, e) else { return false };
            if matches!(e, Proj::Field(_)) && places::nregions(cx.tcx, n.r.ty) > 0 {
                return true;
            }
            pt = n;
        }
        false
    }

    fn access_inner(&mut self, s: &BitSet, place: &Place, depth: Depth, acc: Access, sp: Sp, skip: Option<usize>) {
        let n = self.la.n();
        // Only loans of the accessed local can overlap it.
        let x = place.local.0 as usize;
        for &i in &self.la.by_local[self.la.off[x] as usize..self.la.off[x + 1] as usize] {
            let i = i as usize;
            if !s.contains(i) {
                continue;
            }
            let l = &self.la.loans[i];
            if l.ignored || skip == Some(i) || !conflicts(&l.place, place, depth) {
                continue;
            }
            if l.kind == BorrowKind::Fake {
                // A match guard's shallow fake borrow (rustc's `&fake
                // shallow`): only a write to the place or a prefix of it
                // conflicts, as E0510; reads, moves (the initialization
                // checks see those) and deeper places don't.
                if place.proj.len() > l.place.proj.len() {
                    continue;
                }
                let msg = match acc {
                    Access::Mutate => "cannot assign in match guard",
                    Access::MutBorrow | Access::Activation => "cannot mutably borrow in match guard",
                    _ => continue,
                };
                let (bb, idx) = self.la.cx.cfg.locate(l.point as usize);
                self.rep.err_label(sp, "E0510", msg, Some(self.la.cx.span(bb, idx)), "value is immutable in match guard");
                return;
            }
            let reserved = s.contains(n + i);
            let lmut = l.kind != BorrowKind::Shared;
            let code = match acc {
                Access::ReadCopy if lmut && !reserved => "E0503",
                Access::ReadBorrow if lmut && !reserved => "E0502",
                Access::ReadCopy | Access::ReadBorrow => continue,
                Access::Reservation if lmut => "E0499",
                Access::Reservation => continue,
                Access::MutBorrow | Access::Activation => {
                    if lmut {
                        "E0499"
                    } else {
                        "E0502"
                    }
                }
                Access::Mutate => "E0506",
                Access::Move => "E0505",
                Access::Dead => {
                    self.dead(i, sp);
                    return;
                }
            };
            let (bb, idx) = self.la.cx.cfg.locate(l.point as usize);
            let (label, later) = match code {
                "E0499" => ("first mutable borrow occurs here", "first borrow later used here"),
                "E0502" if lmut => ("the other borrow occurs here", "mutable borrow later used here"),
                "E0502" => ("the other borrow occurs here", "immutable borrow later used here"),
                _ => ("borrow occurs here", "borrow later used here"),
            };
            let at = Some(self.la.cx.span(bb, idx));
            let (use_at, later) = self.later_use(i, later);
            self.rep.err_labels(sp, code, msg(code), &[(at, label), (use_at, later)]);
            return;
        }
    }

    /// A borrowed local dies (plan 5.2 item 8): E0515 when the loan flows
    /// into the return value, else E0716 for a temporary, E0597 for a
    /// variable. Reported at the borrow, as rustc does.
    fn dead(&mut self, i: usize, at: Sp) {
        let cx = self.la.cx;
        let l = &self.la.loans[i];
        let (bb, idx) = cx.cfg.locate(l.point as usize);
        let sp = cx.span(bb, idx);
        let code = if self.la.scopes.to_ret.contains(i) {
            "E0515"
        } else if cx.body.local(l.place.local).kind == LocalKind::Temp {
            "E0716"
        } else {
            "E0597"
        };
        if code == "E0515" {
            self.rep.err_label(sp, code, msg(code), None, "returns a value referencing this");
        } else {
            let (use_at, later) = self.later_use(i, "borrow later used here");
            self.rep.err_labels(sp, code, msg(code), &[(Some(at), "dropped here while still borrowed"), (use_at, later)]);
        }
    }

    /// Why loan `i` is live past this point: the use that keeps it live
    /// (labelled `label`), or, for a loan that flows into the return
    /// value, where it does.
    fn later_use(&self, i: usize, label: &'static str) -> (Option<Sp>, &'static str) {
        let cx = self.la.cx;
        let span = |q: usize| {
            let (bb, idx) = cx.cfg.locate(q);
            Some(cx.span(bb, idx))
        };
        if let Some(q) = regions::later_use(cx, self.la.c, &self.la.scopes.exits, i, self.at) {
            return (span(q), label);
        }
        if self.la.scopes.to_ret.contains(i) {
            if let Some(q) = regions::return_use(cx, self.la.c, i) {
                return (span(q), "returning this value requires that the borrow lasts for the function's lifetime");
            }
        }
        if let Some(q) = regions::drop_use(cx, self.la.c, &self.la.scopes.exits, self.la.drops, i, self.at) {
            return (span(q), "borrow might be used here, when the value is dropped and runs the `Drop` code for its type");
        }
        (None, label)
    }

    fn place_reads(&mut self, s: &BitSet, p: &Place, sp: Sp) {
        for e in &p.proj {
            if let Proj::Index(i) = e {
                self.access(s, &Place::local(*i), Depth::Deep, Access::ReadCopy, sp, None);
            }
        }
    }

    fn operand(&mut self, s: &BitSet, o: &Operand, sp: Sp) {
        match o {
            Operand::Copy(p) => {
                self.place_reads(s, p, sp);
                self.access(s, p, Depth::Deep, Access::ReadCopy, sp, None);
            }
            Operand::Move(p) => {
                self.place_reads(s, p, sp);
                let x = p.local.0 as usize;
                if self.la.off[x] == self.la.off[x + 1] {
                    return; // no loans of this local
                }
                let acc = if super::moves::moves(self.la.cx, p) { Access::Move } else { Access::ReadCopy };
                self.access(s, p, Depth::Deep, acc, sp, None);
            }
            Operand::Const(_) => {}
        }
    }

    fn point(&mut self, s: &BitSet, bb: usize, idx: usize) {
        // Every check is against a loan in scope.
        if s.is_empty() {
            return;
        }
        let cx = self.la.cx;
        let p = cx.cfg.point(bb, idx) as u32;
        self.at = p as usize;
        let sp = cx.span(bb, idx);
        // Activations first, as rustc's check_activations.
        let acts = if self.la.marked.contains(p as usize) { self.la.acts_at(p) } else { &[] };
        for &(_, i) in acts {
            let i = i as usize;
            if s.contains(self.la.n() + i) && s.contains(i) {
                let place = &self.la.loans[i].place;
                self.access(s, place, Depth::Deep, Access::Activation, sp, Some(i));
            }
        }
        let b = &cx.body.blocks[bb];
        if idx < b.stmts.len() {
            match &b.stmts[idx].kind {
                StmtKind::Assign(dest, rv) => {
                    match rv {
                        Rvalue::Ref(k, q) | Rvalue::Subslice(k, q, _, _) => {
                            self.place_reads(s, q, sp);
                            let (acc, depth) = match k {
                                BorrowKind::Shared => (Access::ReadBorrow, Depth::Deep),
                                BorrowKind::Mut => (Access::MutBorrow, Depth::Deep),
                                BorrowKind::TwoPhaseMut => (Access::Reservation, Depth::Deep),
                                // A shallow fake borrow conflicts with no loan, not
                                // even a live `&mut` (rustc's check_access_for_conflict):
                                // only later writes conflict with it.
                                BorrowKind::Fake => (Access::ReadBorrow, Depth::Shallow),
                            };
                            if *k != BorrowKind::Fake {
                                self.access(s, q, depth, acc, sp, None);
                            }
                        }
                        Rvalue::Len(q) => self.access(s, q, Depth::ShallowLen, Access::ReadCopy, sp, None),
                        Rvalue::Discriminant(q) => self.access(s, q, Depth::Shallow, Access::ReadCopy, sp, None),
                        _ => {}
                    }
                    super::moves::rv_operands(rv, |o| self.operand(s, o, sp));
                    self.place_reads(s, dest, sp);
                    self.access(s, dest, Depth::Shallow, Access::Mutate, sp, None);
                }
                StmtKind::SetDiscriminant(q, _) => self.access(s, q, Depth::Shallow, Access::Mutate, sp, None),
                StmtKind::StorageDead(l) => self.access(s, &Place::local(*l), Depth::Shallow, Access::Dead, sp, None),
                _ => {}
            }
            return;
        }
        match &b.term.kind {
            TermKind::SwitchInt { discr, .. } => self.operand(s, discr, sp),
            TermKind::Assert { cond, .. } => self.operand(s, cond, sp),
            TermKind::Call { func, args, dest, .. } => {
                if let Callee::Ptr(o) = func {
                    self.operand(s, o, sp);
                }
                for o in args {
                    self.operand(s, o, sp);
                }
                self.place_reads(s, dest, sp);
                self.access(s, dest, Depth::Shallow, Access::Mutate, sp, None);
            }
            TermKind::Drop { place, target } => {
                // A drop just before an assignment to the same place is the
                // first half of `place = value` (rustc's replace drop).
                let first = cx.body.blocks[target.0 as usize].stmts.first();
                let replace = matches!(first.map(|s| &s.kind), Some(StmtKind::Assign(p, _)) if p == place);
                let acc = if replace { Access::Mutate } else { Access::Dead };
                self.access(s, place, Depth::Drop, acc, sp, None);
            }
            TermKind::Return => {
                // Leaving the function ends every local's storage.
                let n = self.la.n();
                for i in s.iter() {
                    if i >= n {
                        break;
                    }
                    let l = &self.la.loans[i];
                    if !l.ignored && l.kind != BorrowKind::Fake && !l.place.proj.contains(&Proj::Deref) {
                        self.dead(i, sp);
                    }
                }
            }
            _ => {}
        }
    }
}

fn msg(code: &str) -> &'static str {
    match code {
        "E0499" => "cannot borrow as mutable more than once at a time",
        "E0502" => "cannot borrow because it is also borrowed",
        "E0503" => "cannot use because it was mutably borrowed",
        "E0505" => "cannot move out because it is borrowed",
        "E0506" => "cannot assign because it is borrowed",
        "E0515" => "cannot return a reference to data owned by the current function",
        "E0716" => "temporary value dropped while borrowed",
        _ => "borrowed value does not live long enough",
    }
}

/// The activations of two-phase borrows, (point, loan) by point: the
/// uses of each one's destination temporary (other than the borrow
/// itself), from the def/use events of `slot[dest]` (a destination
/// without one, which has no regions, never activates: permissive).
pub fn activations(loans: &[Loan<'_>], slot: &[u32], ev: &Events) -> Vec<(u32, u32)> {
    // A destination belongs to the last two-phase borrow into it.
    let mut of: Vec<(u32, u32)> = Vec::new();
    for (i, l) in loans.iter().enumerate() {
        if let (BorrowKind::TwoPhaseMut, Some(Local(t))) = (l.kind, l.dest) {
            match of.iter_mut().find(|e| e.0 == t) {
                Some(e) => e.1 = i as u32,
                None => of.push((t, i as u32)),
            }
        }
    }
    let mut acts = Vec::new();
    for &(t, i) in &of {
        let k = slot[t as usize];
        if k == u32::MAX {
            continue;
        }
        for &e in ev.of(k as usize) {
            let p = e >> 1;
            if e & 1 == 1 && loans[i as usize].point != p {
                acts.push((p, i));
            }
        }
    }
    super::sort_pairs(&mut acts);
    acts
}

#[cfg(test)]
std::thread_local! {
    pub static PHASE_US: core::cell::RefCell<[f64; 16]> = const { core::cell::RefCell::new([0.0; 16]) };
}
#[cfg(test)]
pub fn lap(i: usize, t: &mut std::time::Instant) {
    let e = t.elapsed().as_secs_f64() * 1e6;
    PHASE_US.with(|p| p.borrow_mut()[i] += e);
    let a = super::tests::NALLOC.with(|n| n.get());
    PHASE_ALLOCS.with(|p| {
        let mut p = p.borrow_mut();
        p[i] += a - p[16];
        p[16] = a;
    });
    *t = std::time::Instant::now();
}
#[cfg(test)]
std::thread_local! {
    /// Allocations per lap; [16] is the count at the last lap.
    pub static PHASE_ALLOCS: core::cell::RefCell<[usize; 17]> = const { core::cell::RefCell::new([0; 17]) };
}
#[cfg(not(test))]
#[inline(always)]
pub fn lap(_: usize, _: &mut ()) {}

pub fn check(mut cx: Cx, rep: &mut Report, cfg: &Config, drops: &[super::moves::DropSite]) {
    #[cfg(test)]
    let mut t = std::time::Instant::now();
    #[cfg(not(test))]
    let mut t = ();
    let c = regions::constraints(&mut cx, rep);
    lap(0, &mut t);
    rep.stats.loans = c.loans.len() as u32;
    rep.stats.constraints = c.cons.len() as u32;
    rep.stats.regions = cx.nregions;
    rep.stats.universal = cx.univ;
    rep.stats.hold(c.cons.len() * 8 + c.loans.len() * core::mem::size_of::<Loan<'_>>());
    let Some(mut vals) = regions::solve(&cx, &c, cfg, rep, drops) else {
        return;
    };
    lap(1, &mut t);
    regions::check_universal(&cx, &vals, rep);
    if c.loans.is_empty() {
        return;
    }
    let n = c.loans.len();
    let acts = core::mem::take(&mut vals.acts);
    let scopes = regions::scopes(&cx, &vals, n);
    drop(vals);
    lap(2, &mut t);
    rep.stats.hold(scopes.exits.len() * 8 + scopes.to_ret.bytes());
    let flow = dataflow::flow_bytes(cx.body.blocks.len(), 2 * n);
    if flow > cfg.max_flow_bytes {
        rep.warn(cx.body.span, "function too large for borrow checking; accepted unchecked");
        return;
    }
    rep.stats.note_bytes(flow);
    lap(3, &mut t);
    let nlocals = cx.body.locals.len();
    let mut off = alloc::vec![0u32; nlocals + 1];
    for l in &c.loans {
        off[l.place.local.0 as usize + 1] += 1;
    }
    for i in 0..nlocals {
        off[i + 1] += off[i];
    }
    let mut by_local = alloc::vec![0u32; n];
    let mut fill = off.clone();
    for (i, l) in c.loans.iter().enumerate() {
        let x = l.place.local.0 as usize;
        by_local[fill[x] as usize] = i as u32;
        fill[x] += 1;
    }
    drop(fill);
    let mut marked = BitSet::new(cx.cfg.points());
    for &(p, _) in scopes.exits.iter().chain(acts.iter()) {
        marked.insert(p as usize);
    }
    let mut issuing = BitSet::new(cx.body.blocks.len());
    for l in &c.loans {
        issuing.insert(cx.cfg.locate(l.point as usize).0);
    }
    let la = Loans { cx: &cx, c: &c, loans: &c.loans, scopes: &scopes, acts: &acts, off, by_local, marked, issuing, drops };
    let res = dataflow::iterate(&la, cx.body, &cx.cfg);
    lap(4, &mut t);
    let mut state = BitSet::new(2 * n);
    let mut ck = Checker { la: &la, rep, at: 0, reported: Vec::new() };
    for bb in 0..cx.body.blocks.len() {
        // No loan in scope on entry and none issued: nothing to report.
        if la.quiet(bb) && res.at.row(bb).iter().all(|&w| w == 0) {
            continue;
        }
        #[cfg(test)]
        PHASE_US.with(|p| p.borrow_mut()[14] += 1.0);
        dataflow::visit_forward(&la, cx.body, &res, bb, &mut state, |idx, s| ck.point(s, bb, idx));
    }
    lap(5, &mut t);
}
