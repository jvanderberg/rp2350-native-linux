//! Move paths, initialization, and the move and initialization errors
//! (plan 5.1), plus what drop elaboration (plan 5.4) needs.
//!
//! A move path is a local plus `Field`/`Downcast` projections (and a
//! Box's `Deref`, its owned contents: M5 5b). Paths exist
//! for the places that are moved from, assigned or dropped (and their
//! prefixes), as in rustc; a use of any place is checked against the
//! closest path at or above it, and a deep use also against the paths
//! below it.
//!
//! One forward analysis tracks four facts per path, in four sections of
//! one domain: maybe initialized (MI), maybe moved (MM), maybe never
//! initialized since its storage began (MN), and ever initialized (EI).
//! MM ∪ MN is "maybe uninitialized"; MM tells E0382 from E0381; EI finds
//! E0384, which also fires after a move.

use alloc::vec::Vec;

use super::bitset::BitSet;
use super::dataflow::{self, Analysis, Sink};
use super::places::{self, Rty};
use super::{Config, Cx, Report};
use crate::syntax::ast::Sp;
use crate::ir::{Bb, Body, Local, LocalKind, Operand, Place, Proj, Rvalue, StmtKind, TermKind};
use crate::ty::TyKind;

pub const NO_PATH: u32 = u32::MAX;

/// The longest array subslice whose elements get move paths.
const MAX_SUBSLICE: u32 = 64;

/// The path step of element `k` of an array.
fn elem(k: u32) -> Proj {
    Proj::ConstIndex { offset: k, min_length: 0, from_end: false }
}

#[derive(Clone, Debug)]
pub struct MovePath {
    pub local: Local,
    pub parent: u32,
    /// The projection from the parent (`Field` or `Downcast`); unused for
    /// a root.
    pub elem: Proj,
    pub first_child: u32,
    pub next_sibling: u32,
}

pub struct MovePaths {
    pub paths: Vec<MovePath>,
    /// Each local's root path, NO_PATH for an untracked local.
    pub root: Vec<u32>,
    /// Some path is a Box's contents (a `Deref` step): only then does
    /// `closest` look for one.
    pub boxes: bool,
}

/// The move-path step for a projection, if it has one. A `ConstIndex`
/// reached without a `Deref` is an element of an array (slices are only
/// behind references), which can be moved out of by a slice pattern; its
/// key counts from the start, so `[a, ..]` and `[.., z]` name elements
/// the same way whichever end the pattern counted from.
#[inline(always)]
fn path_elem(p: Proj) -> Option<Proj> {
    match p {
        // A Deref has a path only under a Box (`add`): elsewhere no child
        // matches it and the walk stops there, as before.
        Proj::Field(_) | Proj::Downcast(_) | Proj::Deref => Some(p),
        Proj::ConstIndex { offset, min_length, from_end } => {
            let offset = if from_end { min_length.wrapping_sub(offset) } else { offset };
            Some(Proj::ConstIndex { offset, min_length: 0, from_end: false })
        }
        _ => None,
    }
}

impl MovePaths {
    /// Paths for user variables, arguments, the return place, and the
    /// temporaries that are dropped (drop elaboration needs them). Other
    /// temporaries are initialized and used once by construction; leaving
    /// them out keeps the sets small (plan 4.3) and can only miss errors.
    pub fn build(cx: &Cx) -> MovePaths {
        let body = cx.body;
        let mut mp = MovePaths { paths: Vec::new(), root: alloc::vec![NO_PATH; body.locals.len()], boxes: false };
        // Temporaries that are dropped, moved from in parts (a scrutinee or
        // a `let` initializer destructured by value), or moved more than
        // once: each of those can be used after a move.
        let nl = body.locals.len();
        let mut dropped = BitSet::new(nl);
        let mut moved = BitSet::new(nl);
        let mut mv = |p: &Place, dropped: &mut BitSet| {
            let l = p.local.0 as usize;
            if body.locals[l].kind != LocalKind::Temp || dropped.contains(l) || !moves(cx, p) {
                return;
            }
            if !p.proj.is_empty() || moved.contains(l) {
                dropped.insert(l);
            }
            moved.insert(l);
        };
        for b in &body.blocks {
            for s in &b.stmts {
                if let StmtKind::Assign(_, rv) = &s.kind {
                    rv_operands(rv, |o| {
                        if let Operand::Move(p) = o {
                            mv(p, &mut dropped)
                        }
                    });
                }
            }
            match &b.term.kind {
                TermKind::Drop { place, .. } => dropped.insert(place.local.0 as usize),
                TermKind::Call { args, .. } => {
                    for o in args {
                        if let Operand::Move(p) = o {
                            mv(p, &mut dropped)
                        }
                    }
                }
                _ => {}
            }
        }
        for (i, d) in body.locals.iter().enumerate() {
            if d.kind != LocalKind::Temp || dropped.contains(i) {
                mp.root[i] = mp.paths.len() as u32;
                mp.paths.push(MovePath {
                    local: Local(i as u32),
                    parent: NO_PATH,
                    elem: Proj::Deref,
                    first_child: NO_PATH,
                    next_sibling: NO_PATH,
                });
            }
        }
        for b in &body.blocks {
            for s in &b.stmts {
                if let StmtKind::Assign(p, rv) = &s.kind {
                    mp.add(cx, p);
                    rv_operands(rv, |o| {
                        if let Operand::Move(p) = o {
                            mp.add(cx, p)
                        }
                    });
                }
            }
            match &b.term.kind {
                TermKind::Call { args, dest, .. } => {
                    mp.add(cx, dest);
                    for o in args {
                        if let Operand::Move(p) = o {
                            mp.add(cx, p)
                        }
                    }
                }
                TermKind::Drop { place, .. } => mp.add(cx, place),
                _ => {}
            }
        }
        mp
    }

    /// Paths for `p` and its prefixes, but none inside a value with a
    /// `Drop` impl (rustc's `InteriorOfTypeWithDestructor`): a move out of
    /// one is E0509, and an assignment to its field (`v.0 = 5`) leaves the
    /// value's own state as it was. A path there would make its drop an
    /// open one, which drops the fields and not the value.
    fn add(&mut self, cx: &Cx, p: &Place) {
        let mut cur = self.root[p.local.0 as usize];
        if cur == NO_PATH {
            return;
        }
        let mut pt = Some(places::PlaceTy { r: cx.local_rty[p.local.0 as usize], variant: None });
        for (i, &e) in p.proj.iter().enumerate() {
            // A Box has a Drop impl, but its contents can be moved out.
            let boxed = e == Proj::Deref && pt.is_some_and(|t| places::is_box(cx.tcx, t.r.ty));
            if let Some(t) = pt {
                if let TyKind::Adt(a, _) = cx.tcx.kind(t.r.ty) {
                    if cx.tcx.adt(*a).has_drop && !boxed {
                        return;
                    }
                }
                pt = places::project(cx.tcx, t, e);
            }
            if e == Proj::Deref && !boxed {
                return;
            }
            self.boxes |= boxed;
            // A by-value subslice of an array moves its elements: give
            // them paths (a long one goes untracked: errors missed only).
            if let Proj::Subslice { from, to, from_end: false } = e {
                if i + 1 == p.proj.len() && to.saturating_sub(from) <= MAX_SUBSLICE {
                    for k in from..to {
                        self.child_or_add(cur, p.local, elem(k));
                    }
                }
                return;
            }
            let Some(e) = path_elem(e) else {
                return;
            };
            cur = self.child_or_add(cur, p.local, e);
        }
    }

    fn child_or_add(&mut self, cur: u32, local: Local, e: Proj) -> u32 {
        if let Some(c) = self.child(cur, e) {
            return c;
        }
        let id = self.paths.len() as u32;
        let first = self.paths[cur as usize].first_child;
        self.paths.push(MovePath { local, parent: cur, elem: e, first_child: NO_PATH, next_sibling: first });
        self.paths[cur as usize].first_child = id;
        id
    }

    #[inline]
    fn child(&self, mp: u32, e: Proj) -> Option<u32> {
        let mut c = self.paths[mp as usize].first_child;
        while c != NO_PATH {
            if self.paths[c as usize].elem == e {
                return Some(c);
            }
            c = self.paths[c as usize].next_sibling;
        }
        None
    }

    pub fn len(&self) -> usize {
        self.paths.len()
    }

    /// The closest path at or above `p` (stopping at a `Deref` or `Index`),
    /// and whether it is `p` itself; None for an untracked local.
    #[inline(always)]
    pub fn closest(&self, p: &Place) -> Option<(u32, bool)> {
        self.closest_in(p.local, &p.proj)
    }
    fn closest_in(&self, local: Local, proj: &[Proj]) -> Option<(u32, bool)> {
        let mut cur = self.root[local.0 as usize];
        if cur == NO_PATH {
            return None;
        }
        for &e in proj {
            let Some(e) = path_elem(e).filter(|&e| e != Proj::Deref || self.boxes) else {
                return Some((cur, false));
            };
            match self.child(cur, e) {
                Some(c) => cur = c,
                None => return Some((cur, false)),
            }
        }
        Some((cur, true))
    }
    pub fn exact(&self, p: &Place) -> Option<u32> {
        match self.closest(p) {
            Some((mp, true)) => Some(mp),
            _ => None,
        }
    }

    /// The paths a move of `p` moves: its own, or for a by-value subslice
    /// of an array, those of its elements.
    pub fn targets(&self, p: &Place, mut f: impl FnMut(u32)) {
        if let Some(mp) = self.exact(p) {
            return f(mp);
        }
        let Some((&Proj::Subslice { from, to, from_end: false }, base)) = p.proj.split_last() else {
            return;
        };
        if let Some((parent, true)) = self.closest_in(p.local, base) {
            for k in from..to {
                match self.child(parent, elem(k)) {
                    Some(c) => f(c),
                    None => return, // not built (too long): untracked
                }
            }
        }
    }

    /// `mp` and every path below it.
    #[inline(always)]
    pub fn each_desc(&self, mp: u32, mut f: impl FnMut(u32)) {
        f(mp);
        let mut c = self.paths[mp as usize].first_child;
        while c != NO_PATH {
            f(c);
            let n = &self.paths[c as usize];
            if n.first_child != NO_PATH {
                c = n.first_child;
                continue;
            }
            // Next sibling, or climb until there is one (but not above mp).
            let mut x = c;
            loop {
                let n = &self.paths[x as usize];
                if n.next_sibling != NO_PATH {
                    c = n.next_sibling;
                    break;
                }
                x = n.parent;
                if x == mp {
                    c = NO_PATH;
                    break;
                }
            }
        }
    }

    #[inline(always)]
    pub fn any_desc(&self, mp: u32, mut f: impl FnMut(u32) -> bool) -> bool {
        let mut any = false;
        self.each_desc(mp, |d| any = any || f(d));
        any
    }

    pub fn bytes(&self) -> usize {
        self.paths.capacity() * core::mem::size_of::<MovePath>() + self.root.len() * 4
    }
}

#[inline(always)]
pub fn rv_operands<'a>(rv: &'a Rvalue, mut f: impl FnMut(&'a Operand)) {
    match rv {
        Rvalue::Use(o) | Rvalue::Repeat(o, _) | Rvalue::UnOp(_, o) | Rvalue::Cast(_, o, _) => f(o),
        Rvalue::BinOp(_, a, b) | Rvalue::CheckedBinOp(_, a, b) | Rvalue::Subslice(_, _, a, b) => {
            f(a);
            f(b)
        }
        Rvalue::Aggregate(_, os) => os.iter().for_each(f),
        Rvalue::Ref(..) | Rvalue::Discriminant(_) | Rvalue::Len(_) | Rvalue::NullaryOp(..) => {}
    }
}

/// Whether `Move(p)` really moves: a move of a `Copy` value (or of a value
/// whose type borrowck can't find) is treated as a copy, the permissive
/// reading.
#[inline]
pub fn moves(cx: &Cx, p: &Place) -> bool {
    if p.proj.is_empty() {
        return cx.local_moves.contains(p.local.0 as usize);
    }
    match cx.place_ty(p) {
        Some(pt) => !cx.tcx.is_copy_in(pt.r.ty, cx.copy_params),
        None => false,
    }
}

pub struct InitAnalysis<'a, 'c> {
    pub cx: &'a Cx<'c>,
    pub mp: &'a MovePaths,
    /// The number of move paths.
    pub n: usize,
}

impl InitAnalysis<'_, '_> {
    #[inline]
    fn init<S: Sink>(&self, place: &Place, s: &mut S) {
        let Some(mp) = self.mp.exact(place) else {
            return;
        };
        let n = self.n;
        self.mp.each_desc(mp, |d| {
            let d = d as usize;
            s.gen(d);
            s.kill(n + d);
            s.kill(2 * n + d);
            s.gen(3 * n + d);
        });
    }
    #[inline]
    fn moved<S: Sink>(&self, place: &Place, s: &mut S) {
        let n = self.n;
        self.mp.targets(place, |mp| {
            self.mp.each_desc(mp, |d| {
                let d = d as usize;
                s.kill(d);
                s.gen(n + d);
            })
        });
    }
    #[inline(always)]
    fn storage<S: Sink>(&self, l: Local, s: &mut S) {
        let n = self.n;
        let r = self.mp.root[l.0 as usize];
        if r == NO_PATH {
            return;
        }
        self.mp.each_desc(r, |d| {
            let d = d as usize;
            s.kill(d);
            s.kill(n + d);
            s.gen(2 * n + d);
            s.kill(3 * n + d);
        });
    }
    #[inline]
    fn operand<S: Sink>(&self, o: &Operand, s: &mut S) {
        // Untracked locals (most temporaries) first: no type walk.
        if let Operand::Move(p) = o {
            if self.mp.root[p.local.0 as usize] != NO_PATH && moves(self.cx, p) {
                self.moved(p, s);
            }
        }
    }
}

impl Analysis for InitAnalysis<'_, '_> {
    const BACKWARD: bool = false;
    fn domain(&self) -> usize {
        4 * self.n
    }
    fn boundary(&self, s: &mut BitSet) {
        let n = self.n;
        for (i, d) in self.cx.body.locals.iter().enumerate() {
            let arg = d.kind == LocalKind::Arg;
            let r = self.mp.root[i];
            if r == NO_PATH {
                continue;
            }
            self.mp.each_desc(r, |p| {
                let p = p as usize;
                if arg {
                    s.insert(p);
                    s.insert(3 * n + p);
                } else {
                    s.insert(2 * n + p);
                }
            });
        }
    }
    fn effect<S: Sink>(&self, body: &Body, bb: usize, idx: usize, s: &mut S) {
        let b = &body.blocks[bb];
        if idx < b.stmts.len() {
            match &b.stmts[idx].kind {
                StmtKind::Assign(p, rv) => {
                    rv_operands(rv, |o| self.operand(o, s));
                    self.init(p, s);
                }
                StmtKind::StorageLive(l) | StmtKind::StorageDead(l) => self.storage(*l, s),
                _ => {}
            }
            return;
        }
        match &b.term.kind {
            TermKind::Call { func, args, dest, .. } => {
                if let crate::ir::Callee::Ptr(o) = func {
                    self.operand(o, s);
                }
                for o in args {
                    self.operand(o, s);
                }
                self.init(dest, s);
            }
            TermKind::Drop { place, .. } => self.moved(place, s),
            TermKind::SwitchInt { discr, .. } => self.operand(discr, s),
            TermKind::Assert { cond, .. } => self.operand(cond, s),
            _ => {}
        }
    }
}

/// How drop elaboration treats a `Drop` terminator (plan 5.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropStyle {
    /// Definitely uninitialized: remove the drop.
    Dead,
    /// Definitely initialized: drop unconditionally.
    Static,
    /// Maybe initialized: guard it with the drop flag of the path.
    Conditional,
    /// The value is there but some fields may have been moved out: drop the
    /// remaining fields one by one (each by the same rules).
    Open,
}

#[derive(Clone, Debug)]
pub struct DropSite {
    pub bb: Bb,
    /// The move path of the dropped place (NO_PATH for a place behind a
    /// reference, which is never dropped through).
    pub path: u32,
    pub style: DropStyle,
    /// For an `Open` drop: each path at or below `path` with whether it is
    /// maybe initialized and maybe uninitialized there.
    pub parts: Vec<(u32, bool, bool)>,
}

/// What drop elaboration needs from the initialization analysis.
pub struct DropElab {
    pub paths: MovePaths,
    pub drops: Vec<DropSite>,
    /// The paths that need a drop flag: maybe initialized and maybe
    /// uninitialized at some drop.
    pub flagged: BitSet,
    /// Where a flagged path becomes initialized (true) or not (false):
    /// (point, path, init), in point order, as the init analysis's effects
    /// (the flag follows the path's maybe-init bit, so on any one run it
    /// is the path's state).
    pub events: Vec<(u32, u32, bool)>,
}

/// rustc's drop style (`elaborate_drops`), from whether any part of the
/// path is maybe initialized / maybe uninitialized, and whether it has
/// parts below it.
pub fn drop_style(maybe_init: bool, maybe_uninit: bool, multipart: bool) -> DropStyle {
    match (maybe_init, maybe_uninit, multipart) {
        (false, _, _) => DropStyle::Dead,
        (true, false, _) => DropStyle::Static,
        (true, true, false) => DropStyle::Conditional,
        (true, true, true) => DropStyle::Open,
    }
}

/// Records the flag events of one point.
struct FlagSink<'a> {
    flagged: &'a BitSet,
    n: usize,
    point: u32,
    out: &'a mut Vec<(u32, u32, bool)>,
}

impl Sink for FlagSink<'_> {
    fn gen(&mut self, i: usize) {
        if i < self.n && self.flagged.contains(i) {
            self.out.push((self.point, i as u32, true));
        }
    }
    fn kill(&mut self, i: usize) {
        if i < self.n && self.flagged.contains(i) {
            self.out.push((self.point, i as u32, false));
        }
    }
}

/// The label of a move site found by `move_site` (`(span, into a
/// closure)`): rustc's "value moved into closure here" for a by-value
/// capture.
fn moved_label(at: Option<(Sp, bool)>, sp: Sp) -> &'static str {
    match at {
        Some((_, true)) => "value moved into closure here",
        Some((a, _)) if a == sp => "value moved here, in previous iteration of loop",
        _ => "value moved here",
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Use {
    /// The place and everything in it (operands, borrows).
    Deep,
    /// Only the place's own path (Len, discriminant, assignment prefixes).
    Shallow,
}

struct Checker<'a, 'c> {
    cx: &'a Cx<'c>,
    rep: &'a mut Report,
    mp: &'a MovePaths,
    n: usize,
    /// The point being checked.
    at: (usize, usize),
    /// Locals an E0381 was reported for: once each, as rustc's
    /// `uninitialized_error_reported`.
    uninit_reported: BitSet,
}

impl Checker<'_, '_> {
    /// E0382 or E0381 if `mp` is maybe uninitialized in `s`.
    fn path_uninit(&mut self, s: &BitSet, mp: u32, sp: Sp) -> bool {
        let m = mp as usize;
        if s.contains(self.n + m) {
            let at = self.move_site(mp);
            self.rep.err_label(sp, "E0382", "use of moved value", at.map(|a| a.0), moved_label(at, sp));
            true
        } else if s.contains(2 * self.n + m) {
            let l = self.mp.paths[m].local.0 as usize;
            if !self.uninit_reported.contains(l) {
                self.uninit_reported.insert(l);
                self.rep.err(sp, "E0381", "used binding isn't initialized");
            }
            true
        } else {
            false
        }
    }

    /// Whether paths `a` and `b` overlap (one is at or below the other).
    fn related(&self, a: u32, b: u32) -> bool {
        let up = |mut x: u32, y: u32| {
            while x != NO_PATH {
                if x == y {
                    return true;
                }
                x = self.mp.paths[x as usize].parent;
            }
            false
        };
        up(a, b) || up(b, a)
    }

    /// Whether point (bb, idx) moves (or drops) a path overlapping `mp`.
    fn moves_at(&self, bb: usize, idx: usize, mp: u32) -> bool {
        let b = &self.cx.body.blocks[bb];
        let mut hit = false;
        let mut op = |o: &Operand| {
            if let Operand::Move(p) = o {
                if moves(self.cx, p) {
                    self.mp.targets(p, |q| hit |= self.related(q, mp));
                }
            }
        };
        if idx < b.stmts.len() {
            if let StmtKind::Assign(_, rv) = &b.stmts[idx].kind {
                rv_operands(rv, &mut op);
            }
        } else {
            match &b.term.kind {
                TermKind::Call { args, .. } => args.iter().for_each(&mut op),
                TermKind::Drop { place, .. } => {
                    if let Some(q) = self.mp.exact(place) {
                        hit |= self.related(q, mp);
                    }
                }
                _ => {}
            }
        }
        hit
    }

    /// The nearest move of `mp` before the current point, searching the CFG
    /// backwards (only when reporting E0382, for its label), and whether
    /// it moves into a closure's environment.
    fn move_site(&self, mp: u32) -> Option<(Sp, bool)> {
        let cfg = &self.cx.cfg;
        let mut seen = BitSet::new(cfg.points());
        let mut work: Vec<(usize, usize)> = Vec::new();
        let back = |bb: usize, idx: usize, work: &mut Vec<(usize, usize)>| {
            if idx > 0 {
                work.push((bb, idx - 1));
            } else {
                for &p in cfg.preds(bb) {
                    let p = p as usize;
                    work.push((p, self.cx.body.blocks[p].stmts.len()));
                }
            }
        };
        back(self.at.0, self.at.1, &mut work);
        while let Some((bb, idx)) = work.pop() {
            let p = cfg.point(bb, idx);
            if seen.contains(p) {
                continue;
            }
            seen.insert(p);
            if self.moves_at(bb, idx, mp) {
                let b = &self.cx.body.blocks[bb];
                let closure = b.stmts.get(idx).is_some_and(|st| matches!(&st.kind, StmtKind::Assign(_, Rvalue::Aggregate(crate::ir::AggKind::Closure(..), _))));
                return Some((self.cx.span(bb, idx), closure));
            }
            back(bb, idx, &mut work);
        }
        None
    }

    fn check_use(&mut self, s: &BitSet, p: &Place, u: Use, sp: Sp) {
        self.index_locals(s, p, sp);
        let Some((mp, exact)) = self.mp.closest(p) else {
            return;
        };
        if self.path_uninit(s, mp, sp) {
            return;
        }
        if u == Use::Deep && (exact || matches!(p.proj.last(), Some(Proj::Subslice { .. }))) {
            // The place and what is below it; for a subslice of an array,
            // its elements (no other path is below one).
            let n = self.n;
            let mut moved = false;
            let mut uninit = false;
            self.mp.targets(p, |t| {
                self.mp.each_desc(t, |d| {
                    moved |= s.contains(n + d as usize);
                    uninit |= s.contains(2 * n + d as usize);
                })
            });
            if moved {
                let at = self.move_site(mp);
                self.rep.err_label(sp, "E0382", "use of partly moved value", at.map(|a| a.0), moved_label(at, sp));
            } else if uninit {
                self.rep.err(sp, "E0381", "used binding is partly uninitialized");
            }
        }
    }

    fn index_locals(&mut self, s: &BitSet, p: &Place, sp: Sp) {
        for e in &p.proj {
            if let Proj::Index(i) = e {
                let r = self.mp.root[i.0 as usize];
                if r != NO_PATH {
                    self.path_uninit(s, r, sp);
                }
            }
        }
    }

    fn operand(&mut self, s: &BitSet, o: &Operand, sp: Sp) {
        match o {
            Operand::Copy(p) => self.check_use(s, p, Use::Deep, sp),
            Operand::Move(p) => {
                self.check_use(s, p, Use::Deep, sp);
                if moves(self.cx, p) {
                    self.move_out(p, sp);
                }
            }
            Operand::Const(_) => {}
        }
    }

    /// The operands of one statement, left to right, each seeing the moves
    /// of those before it (`(s, s)`, `f(s, s)`, `f(s, s.x)`: E0382), on a
    /// copy of the state (only statements with a move and another place
    /// operand come here).
    fn operands_in_order(&mut self, s: &BitSet, ops: &[&Operand], sp: Sp) {
        let mut t = s.clone();
        let a = InitAnalysis { cx: self.cx, mp: self.mp, n: self.n };
        for o in ops {
            self.operand(&t, o, sp);
            a.operand(o, &mut t);
        }
    }

    /// E0507/E0508/E0509: moves out of a borrow, out of an array or slice
    /// element by index (or of a slice at all), or out of a type that
    /// implements `Drop`. As rustc, a move through a reference is E0508
    /// when what the reference points to is an array or a slice.
    fn move_out(&mut self, p: &Place, sp: Sp) {
        use crate::ty::TyKind;
        let tcx = self.cx.tcx;
        let mut pt = places::PlaceTy { r: self.cx.local_rty[p.local.0 as usize], variant: None };
        let mut index = false;
        let mut drop_field = false;
        for &e in &p.proj {
            match e {
                // Out of a Box: allowed (its contents are owned).
                Proj::Deref if places::is_box(tcx, pt.r.ty) => {}
                Proj::Deref => {
                    let target = places::project(tcx, pt, e).map(|t| tcx.kind(t.r.ty));
                    if matches!(target, Some(TyKind::Array(..) | TyKind::Slice(_))) {
                        self.rep.err(sp, "E0508", "cannot move out of an array or slice element");
                    } else {
                        self.rep.err(sp, "E0507", "cannot move out of a borrow");
                    }
                    return;
                }
                Proj::Index(_) => index = true,
                Proj::Field(_) => {
                    if let TyKind::Adt(a, _) = tcx.kind(pt.r.ty) {
                        drop_field |= tcx.adt(*a).has_drop;
                    }
                }
                // An array element or subslice by a slice pattern: move
                // paths of their own (not reached through a Deref, so not
                // of a slice).
                Proj::ConstIndex { .. } | Proj::Subslice { .. } | Proj::Downcast(_) => {}
            }
            match places::project(tcx, pt, e) {
                Some(n) => pt = n,
                None => break,
            }
        }
        if index {
            self.rep.err(sp, "E0508", "cannot move out of an array element");
        } else if drop_field {
            self.rep.err(sp, "E0509", "cannot move out of a type that implements Drop");
        }
    }

    /// An assignment to `p`: its prefixes must be initialized, and a whole
    /// immutable user local may be assigned once (E0384).
    fn assign(&mut self, s: &BitSet, p: &Place, sp: Sp) {
        self.index_locals(s, p, sp);
        let body = self.cx.body;
        if p.proj.is_empty() {
            let d = body.local(p.local);
            let r = self.mp.root[p.local.0 as usize];
            if matches!(d.kind, LocalKind::User | LocalKind::Arg) && !d.mutable && r != NO_PATH && s.contains(3 * self.n + r as usize) {
                self.rep.err(sp, "E0384", "cannot assign twice to immutable variable");
            }
            return;
        }
        // Prefixes, longest first (rustc's check_if_assigned_path_is_moved).
        for i in (0..p.proj.len()).rev() {
            let base = Place { local: p.local, proj: p.proj[..i].to_vec() };
            match p.proj[i] {
                Proj::Index(_) => {
                    self.check_use(s, &base, Use::Deep, sp);
                    break;
                }
                Proj::Deref => {
                    self.check_use(s, &base, Use::Shallow, sp);
                    break;
                }
                _ => {
                    if let Some(mp) = self.mp.exact(&base) {
                        let r = self.mp.root[p.local.0 as usize];
                        if self.path_uninit(s, mp, sp) {
                            // (initializing part of a never-initialized
                            // value: that error, not E0594 too; a moved-out
                            // one gets both, like rustc)
                            if r == NO_PATH || !s.contains(3 * self.n + r as usize) {
                                return;
                            }
                            break;
                        }
                    }
                }
            }
        }
        let r = self.cx.local_rty[p.local.0 as usize];
        if !places::is_mutable(self.cx.tcx, body, r, p) {
            self.rep.err(sp, "E0594", "cannot assign to an immutable place");
        }
    }

    fn borrow_mut(&mut self, p: &Place, sp: Sp) {
        let r: Rty = self.cx.local_rty[p.local.0 as usize];
        if !places::is_mutable(self.cx.tcx, self.cx.body, r, p) {
            self.rep.err(sp, "E0596", "cannot borrow as mutable");
        }
    }

    fn point(&mut self, s: &BitSet, bb: usize, idx: usize, out: &mut DropElab) {
        self.at = (bb, idx);
        let body = self.cx.body;
        let b = &body.blocks[bb];
        if idx < b.stmts.len() {
            let st = &b.stmts[idx];
            let sp = self.cx.span(bb, idx);
            match &st.kind {
                StmtKind::Assign(p, rv) => {
                    match rv {
                        // A guard's fake borrow reads only the place itself.
                        Rvalue::Ref(crate::ir::BorrowKind::Fake, q) => self.check_use(s, q, Use::Shallow, sp),
                        Rvalue::Ref(k, q) | Rvalue::Subslice(k, q, _, _) => {
                            self.check_use(s, q, Use::Deep, sp);
                            // A unique capture (`&uniq *r`, r an immutable
                            // binding of a `&mut`) needs no `mut` binding,
                            // which is_mutable already allows through a
                            // deref; through a `&`, or of a bare immutable
                            // local (which rustc never captures uniquely),
                            // it is E0596 as a `&mut`.
                            if *k != crate::ir::BorrowKind::Shared {
                                self.borrow_mut(q, sp);
                            }
                        }
                        Rvalue::Len(q) | Rvalue::Discriminant(q) => self.check_use(s, q, Use::Shallow, sp),
                        _ => {}
                    }
                    let (mut moves, mut places) = (0, 0);
                    rv_operands(rv, |o| {
                        moves += matches!(o, Operand::Move(_)) as u32;
                        places += !matches!(o, Operand::Const(_)) as u32;
                    });
                    if moves == 0 || places < 2 {
                        rv_operands(rv, |o| self.operand(s, o, sp));
                    } else {
                        let mut v = Vec::new();
                        rv_operands(rv, |o| v.push(o));
                        self.operands_in_order(s, &v, sp);
                    }
                    self.assign(s, p, sp);
                }
                // rustc doesn't check a FakeRead (of a match scrutinee) for
                // initialization: `drop(m); match m { _ => {} }` and a
                // partly moved `(_, _)` are accepted; the switch on a
                // discriminant reads, and is checked, where there is one.
                StmtKind::FakeRead(_) => {}
                StmtKind::SetDiscriminant(p, _) => self.check_use(s, p, Use::Shallow, sp),
                _ => {}
            }
            return;
        }
        let sp = self.cx.span(bb, idx);
        match &b.term.kind {
            TermKind::Call { func, args, dest, .. } => {
                let ptr = match func {
                    crate::ir::Callee::Ptr(o) => Some(o),
                    _ => None,
                };
                let all = || ptr.into_iter().chain(args);
                let moves = all().filter(|o| matches!(o, Operand::Move(_))).count();
                if moves == 0 || all().filter(|o| !matches!(o, Operand::Const(_))).count() < 2 {
                    for o in all() {
                        self.operand(s, o, sp);
                    }
                } else {
                    let v: Vec<&Operand> = all().collect();
                    self.operands_in_order(s, &v, sp);
                }
                self.assign(s, dest, sp);
            }
            TermKind::SwitchInt { discr, .. } => self.operand(s, discr, sp),
            TermKind::Assert { cond, .. } => self.operand(s, cond, sp),
            TermKind::Drop { place, .. } => {
                let mut parts = Vec::new();
                let (path, style) = if let Some(mp) = self.mp.exact(place) {
                    let n = self.n;
                    let mi = |d: u32| s.contains(d as usize);
                    let mu = |d: u32| s.contains(n + d as usize) || s.contains(2 * n + d as usize);
                    let multi = self.mp.paths[mp as usize].first_child != NO_PATH;
                    let style = drop_style(self.mp.any_desc(mp, mi), self.mp.any_desc(mp, mu), multi);
                    if style != DropStyle::Dead {
                        self.mp.each_desc(mp, |d| {
                            if mi(d) && mu(d) {
                                out.flagged.insert(d as usize);
                            }
                        });
                    }
                    if style == DropStyle::Open {
                        self.mp.each_desc(mp, |d| parts.push((d, mi(d), mu(d))));
                    }
                    (mp, style)
                } else {
                    (NO_PATH, DropStyle::Static)
                };
                out.drops.push(DropSite { bb: Bb(bb as u32), path, style, parts });
            }
            _ => {}
        }
    }
}

/// Run the initialization analysis and report its errors.
pub fn check(cx: &Cx, rep: &mut Report, cfg: &Config) -> DropElab {
    #[cfg(test)]
    let mut t = std::time::Instant::now();
    #[cfg(not(test))]
    let mut t = ();
    let mp = MovePaths::build(cx);
    let n = mp.len();
    let mut out = DropElab { paths: MovePaths { paths: Vec::new(), root: Vec::new(), boxes: false }, drops: Vec::new(), flagged: BitSet::new(n), events: Vec::new() };
    rep.stats.move_paths = n as u32;
    let flow = dataflow::flow_bytes(cx.body.blocks.len(), 4 * n);
    if flow > cfg.max_flow_bytes {
        rep.warn(cx.body.span, "function too large for move checking; accepted unchecked");
        // Drop elaboration without the analysis: every part maybe
        // initialized and maybe not, so every drop goes by flags (correct,
        // only slower).
        for (bb, b) in cx.body.blocks.iter().enumerate() {
            let TermKind::Drop { place, .. } = &b.term.kind else { continue };
            let mut parts = Vec::new();
            let (path, style) = match mp.exact(place) {
                Some(p) => {
                    mp.each_desc(p, |d| {
                        out.flagged.insert(d as usize);
                        parts.push((d, true, true));
                    });
                    let style = drop_style(true, true, mp.paths[p as usize].first_child != NO_PATH);
                    if style != DropStyle::Open {
                        parts.clear();
                    }
                    (p, style)
                }
                None => (NO_PATH, DropStyle::Static),
            };
            out.drops.push(DropSite { bb: Bb(bb as u32), path, style, parts });
        }
        flag_events(&InitAnalysis { cx, mp: &mp, n }, &mut out);
        out.paths = mp;
        return out;
    }
    let a = InitAnalysis { cx, mp: &mp, n };
    let res = dataflow::iterate(&a, cx.body, &cx.cfg);
    super::loans::lap(6, &mut t);
    rep.stats.note_bytes(flow + mp.bytes());
    let mut state = BitSet::new(4 * n);
    let mut ck = Checker { cx, rep, mp: &mp, n, at: (0, 0), uninit_reported: BitSet::new(cx.body.locals.len()) };
    for bb in 0..cx.body.blocks.len() {
        dataflow::visit_forward(&a, cx.body, &res, bb, &mut state, |idx, s| ck.point(s, bb, idx, &mut out));
    }
    flag_events(&a, &mut out);
    super::loans::lap(7, &mut t);
    out.paths = mp;
    out
}

/// The flag events: one pass over the body's effects (no fixpoint).
fn flag_events(a: &InitAnalysis, out: &mut DropElab) {
    if out.flagged.is_empty() {
        return;
    }
    let body = a.cx.body;
    let mut ev = Vec::new();
    for (bb, b) in body.blocks.iter().enumerate() {
        for idx in 0..=b.stmts.len() {
            let point = a.cx.cfg.point(bb, idx) as u32;
            let mut sink = FlagSink { flagged: &out.flagged, n: a.n, point, out: &mut ev };
            a.effect(body, bb, idx, &mut sink);
        }
    }
    out.events = ev;
}
