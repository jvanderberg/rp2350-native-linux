//! Drop elaboration (plan 5.4): rewrite each `Drop` terminator so that,
//! afterwards, a `Drop` always finds its place initialized, as codegen
//! wants (it calls the type's drop glue on it).
//!
//! From the init analysis (`moves::DropElab`), as rustc's elaborate_drops:
//! - a drop of a place definitely uninitialized (`Dead`) becomes a goto;
//! - definitely initialized (`Static`), it stays;
//! - maybe initialized (`Conditional`), it tests the path's drop flag;
//! - initialized but maybe partly moved out (`Open`), it drops the parts
//!   still there one by one, each by the same rules (an enum first
//!   switches on its discriminant).
//!
//! A drop flag is a `u8` local per path that needs one. It is set at entry
//! (1 for an argument, else 0) and at each point the init analysis gens or
//! kills the path's maybe-init bit, so on any run it says whether the path
//! is initialized.

use alloc::vec;
use alloc::vec::Vec;

use super::moves::{drop_style, DropElab, DropStyle, MovePaths, NO_PATH};
use crate::ir::{Bb, Block, Body, Const, ConstKind, Local, LocalDecl, LocalKind, Operand, Place, Proj, Rvalue, Stmt, StmtKind, TermKind, Terminator};
use crate::syntax::ast::Sp;
use crate::ty::{IntTy, Mutbl, Tcx, TyId, TyKind};

const NO_LOCAL: Local = Local(u32::MAX);

/// Rewrite `body`'s drops by `el` (from `moves::check` on the same body).
/// Some(span) of a drop of a Box whose contents were moved out but whose
/// `box_frees` has no entry (sema's to provide): the body must be
/// rejected, since its elaboration is incomplete.
pub fn elaborate(tcx: &mut Tcx, body: &mut Body, el: &DropElab) -> Option<Sp> {
    // Borrowck's false edges go (rustc's CleanupPostBorrowck): what runs
    // takes the real one.
    let mut false_edges = false;
    for b in body.blocks.iter_mut() {
        if let TermKind::FalseEdge { real, .. } = b.term.kind {
            b.term.kind = TermKind::Goto(real);
            false_edges = true;
        }
    }
    let mut missing = None;
    if !el.drops.is_empty() {
        missing = drops(tcx, body, el);
    }
    // The blocks only an imaginary edge reached (the arms after an
    // irrefutable one, a guard's other arms) go: after elaboration, whose
    // drop sites are numbered by the blocks as borrowck saw them.
    if false_edges {
        prune(body);
    }
    missing
}

/// Removes the blocks not reachable from the entry, renumbering the rest
/// in order.
fn prune(body: &mut Body) {
    let n = body.blocks.len();
    let mut seen = vec![false; n];
    let mut stack = vec![0usize];
    seen[0] = true;
    while let Some(b) = stack.pop() {
        crate::ir::build::for_succs(&body.blocks[b].term.kind, |s| {
            let s = s.0 as usize;
            if !seen[s] {
                seen[s] = true;
                stack.push(s);
            }
        });
    }
    if seen.iter().all(|&x| x) {
        return;
    }
    let mut map = vec![u32::MAX; n];
    let mut k = 0;
    for (i, &live) in seen.iter().enumerate() {
        if live {
            map[i] = k;
            k += 1;
        }
    }
    let old = core::mem::take(&mut body.blocks);
    for (i, mut b) in old.into_iter().enumerate() {
        if seen[i] {
            succs_mut(&mut b.term.kind, |t| t.0 = map[t.0 as usize]);
            body.blocks.push(b);
        }
    }
}

fn succs_mut(t: &mut TermKind, mut f: impl FnMut(&mut Bb)) {
    match t {
        TermKind::Goto(b) | TermKind::Drop { target: b, .. } | TermKind::Assert { target: b, .. } => f(b),
        TermKind::FalseEdge { real, imaginary } => {
            f(real);
            f(imaginary);
        }
        TermKind::SwitchInt { targets, otherwise, .. } => {
            targets.iter_mut().for_each(|(_, b)| f(b));
            f(otherwise);
        }
        TermKind::Call { target: Some(b), .. } => f(b),
        TermKind::Call { target: None, .. } | TermKind::Return | TermKind::Unreachable => {}
    }
}

fn drops(tcx: &mut Tcx, body: &mut Body, el: &DropElab) -> Option<Sp> {
    let mp = &el.paths;
    let span = body.span;
    let u8t = tcx.intern(TyKind::Int(IntTy::U8));
    let mut flag = vec![NO_LOCAL; mp.len()];
    let mut init = Vec::new();
    for p in el.flagged.iter() {
        let l = Local(body.locals.len() as u32);
        flag[p] = l;
        body.locals.push(LocalDecl { ty: u8t, kind: LocalKind::Temp, mutable: true, name: None, span });
        let arg = body.locals[mp.paths[p].local.0 as usize].kind == LocalKind::Arg;
        init.push(set(u8t, l, arg, span));
    }
    // The flag events, by block: statement ones after their statement;
    // a terminator's before it, except a call's initialization of its
    // destination (on the return edge) and a drop's (after the drop).
    let mut start = Vec::with_capacity(body.blocks.len());
    let mut p = 0u32;
    for b in &body.blocks {
        start.push(p);
        p += b.stmts.len() as u32 + 1;
    }
    let mut drop_after: Vec<Vec<Stmt>> = vec![Vec::new(); body.blocks.len()];
    let mut ev = &el.events[..];
    for bb in 0..body.blocks.len() {
        let len = body.blocks[bb].stmts.len();
        let end = start[bb] + len as u32;
        let k = ev.partition_point(|e| e.0 <= end);
        let (here, rest) = ev.split_at(k);
        ev = rest;
        if here.is_empty() {
            continue;
        }
        let b = &mut body.blocks[bb];
        let tspan = b.term.span;
        let old = core::mem::take(&mut b.stmts);
        let mut i = 0;
        for (idx, st) in old.into_iter().enumerate() {
            let sp = st.span;
            b.stmts.push(st);
            while i < here.len() && here[i].0 == start[bb] + idx as u32 {
                b.stmts.push(set(u8t, flag[here[i].1 as usize], here[i].2, sp));
                i += 1;
            }
        }
        let term: Vec<Stmt> = here[i..].iter().map(|e| set(u8t, flag[e.1 as usize], e.2, tspan)).collect();
        if term.is_empty() {
            continue;
        }
        let (before, after): (Vec<Stmt>, Vec<Stmt>) = match &b.term.kind {
            TermKind::Call { .. } => term.into_iter().partition(|s| is_clear(s)),
            TermKind::Drop { .. } => (Vec::new(), term),
            _ => (term, Vec::new()),
        };
        b.stmts.extend(before);
        if after.is_empty() {
            continue;
        }
        if let TermKind::Drop { .. } = b.term.kind {
            drop_after[bb] = after;
        } else if let TermKind::Call { target: Some(t), .. } = b.term.kind {
            let e = Bb(body.blocks.len() as u32);
            body.blocks.push(Block { stmts: after, term: Terminator { kind: TermKind::Goto(t), span: tspan } });
            if let TermKind::Call { target, .. } = &mut body.blocks[bb].term.kind {
                *target = Some(e);
            }
        }
    }
    // The drops.
    let mut lo = Lower { tcx, body, mp, flag: &flag, parts: &[], missing: None };
    for site in &el.drops {
        let bb = site.bb.0 as usize;
        let tspan = lo.body.blocks[bb].term.span;
        let TermKind::Drop { place, target } = lo.body.blocks[bb].term.kind.clone() else {
            continue;
        };
        let after = core::mem::take(&mut drop_after[bb]);
        let succ = if after.is_empty() { target } else { lo.block(after, TermKind::Goto(target), tspan) };
        lo.parts = &site.parts;
        let kind = match site.style {
            DropStyle::Dead => TermKind::Goto(succ),
            DropStyle::Static => TermKind::Drop { place, target: succ },
            DropStyle::Conditional => {
                let then = lo.block(Vec::new(), TermKind::Drop { place, target: succ }, tspan);
                test(flag[site.path as usize], then, succ)
            }
            DropStyle::Open => TermKind::Goto(lo.open(place, site.path, succ, tspan)),
        };
        lo.body.blocks[bb].term.kind = kind;
    }
    let missing = lo.missing;
    // The flags' values at entry, before block 0 (a block of its own when
    // something jumps back to block 0).
    if init.is_empty() {
        return missing;
    }
    let body = lo.body;
    let mut to_entry = false;
    for b in &body.blocks {
        super::dataflow::for_each_succ(&b.term, |s| to_entry |= s == 0);
    }
    if to_entry {
        let n = Bb(body.blocks.len() as u32);
        let first = core::mem::replace(&mut body.blocks[0], Block { stmts: init, term: Terminator { kind: TermKind::Goto(n), span } });
        body.blocks.push(first);
        for b in body.blocks.iter_mut().skip(1) {
            retarget(&mut b.term.kind, n);
        }
    } else {
        let b = &mut body.blocks[0];
        init.append(&mut b.stmts);
        b.stmts = init;
    }
    missing
}

fn set(u8t: TyId, l: Local, v: bool, span: Sp) -> Stmt {
    let c = Const { ty: u8t, kind: ConstKind::Int(v as u64) };
    Stmt { kind: StmtKind::Assign(Place::local(l), Rvalue::Use(Operand::Const(c))), span }
}

fn is_clear(s: &Stmt) -> bool {
    matches!(&s.kind, StmtKind::Assign(_, Rvalue::Use(Operand::Const(Const { kind: ConstKind::Int(0), .. }))))
}

/// `if flag != 0 { then } else { otherwise }`.
fn test(flag: Local, then: Bb, otherwise: Bb) -> TermKind {
    TermKind::SwitchInt { discr: Operand::Copy(Place::local(flag)), targets: vec![(0, otherwise)], otherwise: then }
}

/// Jumps to block 0 go to `n` instead.
fn retarget(t: &mut TermKind, n: Bb) {
    succs_mut(t, |b| {
        if b.0 == 0 {
            *b = n
        }
    });
}

struct Lower<'a> {
    tcx: &'a mut Tcx,
    body: &'a mut Body,
    mp: &'a MovePaths,
    flag: &'a [Local],
    /// The current open drop's parts: (path, maybe init, maybe uninit).
    parts: &'a [(u32, bool, bool)],
    /// A Box drop that found no `box_frees` entry.
    missing: Option<Sp>,
}

impl Lower<'_> {
    fn temp(&mut self, ty: TyId, span: Sp) -> Local {
        self.body.locals.push(LocalDecl { ty, kind: LocalKind::Temp, mutable: false, name: None, span });
        Local(self.body.locals.len() as u32 - 1)
    }

    fn block(&mut self, stmts: Vec<Stmt>, kind: TermKind, span: Sp) -> Bb {
        self.body.blocks.push(Block { stmts, term: Terminator { kind, span } });
        Bb(self.body.blocks.len() as u32 - 1)
    }

    /// Path `p`'s own (maybe init, maybe uninit) at the open drop.
    fn state(&self, p: u32) -> (bool, bool) {
        self.parts.iter().find(|x| x.0 == p).map_or((true, true), |x| (x.1, x.2))
    }

    /// Drop `place` (path `p`) by its style, then go to `succ`.
    fn drop(&mut self, place: Place, p: u32, succ: Bb, span: Sp) -> Bb {
        let (mut mi, mut mu) = (false, false);
        self.mp.each_desc(p, |d| {
            let (i, u) = self.state(d);
            mi |= i;
            mu |= u;
        });
        match drop_style(mi, mu, self.mp.paths[p as usize].first_child != NO_PATH) {
            DropStyle::Dead => succ,
            DropStyle::Static => self.block(Vec::new(), TermKind::Drop { place, target: succ }, span),
            DropStyle::Conditional => self.conditional(place, p, succ, span),
            DropStyle::Open => self.open(place, p, succ, span),
        }
    }

    /// Drop `place` by path `p`'s own state only (a part with no path of
    /// its own is initialized exactly when `p` is).
    fn shallow(&mut self, place: Place, p: u32, succ: Bb, span: Sp) -> Bb {
        match self.state(p) {
            (false, _) => succ,
            (true, false) => self.block(Vec::new(), TermKind::Drop { place, target: succ }, span),
            (true, true) => self.conditional(place, p, succ, span),
        }
    }

    fn conditional(&mut self, place: Place, p: u32, succ: Bb, span: Sp) -> Bb {
        let then = self.block(Vec::new(), TermKind::Drop { place, target: succ }, span);
        let t = test(self.flag[p as usize], then, succ);
        self.block(Vec::new(), t, span)
    }

    /// The part of `place` at `step` (path `child` of `p` if it has one).
    fn part(&mut self, place: &Place, p: u32, step: Proj, ty: TyId, succ: Bb, span: Sp) -> Bb {
        let cp = self.tcx.fns.get(self.body.func.0 as usize).map_or(0, |f| f.copy_params);
        if self.tcx.is_copy_in(ty, cp) {
            return succ; // nothing to drop
        }
        let mut q = place.clone();
        q.proj.push(step);
        match self.child(p, step) {
            Some(c) => self.drop(q, c, succ, span),
            None => self.shallow(q, p, succ, span),
        }
    }

    fn child(&self, p: u32, step: Proj) -> Option<u32> {
        let mut c = self.mp.paths[p as usize].first_child;
        while c != NO_PATH {
            if self.mp.paths[c as usize].elem == step {
                return Some(c);
            }
            c = self.mp.paths[c as usize].next_sibling;
        }
        None
    }

    /// Drop the parts of `place` (path `p`) still there, first to last.
    fn open(&mut self, place: Place, p: u32, succ: Bb, span: Sp) -> Bb {
        let (ty, variant) = self.place_ty(&place);
        let kind = self.tcx.kind(ty).clone();
        match kind {
            TyKind::Tuple(ts) => {
                let mut next = succ;
                for (i, &t) in ts.iter().enumerate().rev() {
                    next = self.part(&place, p, Proj::Field(i as u32), t, next, span);
                }
                next
            }
            // An FnOnce body's environment, partly moved: its upvars, as a
            // tuple's.
            TyKind::Closure(c, args) => {
                let ts = self.tcx.upvar_tys(c, &args);
                let mut next = succ;
                for (i, &t) in ts.iter().enumerate().rev() {
                    next = self.part(&place, p, Proj::Field(i as u32), t, next, span);
                }
                next
            }
            // 3.9: a const parameter's length (LENP + i) can't be
            // unrolled; sema rejects moving out of one, so this is a
            // backstop: the body is rejected, never looped 4 billion times.
            TyKind::Array(_, n) if n >= crate::ty::LENP => {
                self.missing.get_or_insert(span);
                succ
            }
            TyKind::Array(t, n) => {
                let mut next = succ;
                for k in (0..n).rev() {
                    let step = Proj::ConstIndex { offset: k, min_length: 0, from_end: false };
                    next = self.part(&place, p, step, t, next, span);
                }
                next
            }
            // A Box with its contents (partly) moved out (M5 5b): what is
            // left of them, by their own state, then the allocation, by
            // the Box's own (sema's box_free: `_p = copy (b.0); free(move
            // _p)`; its Drop impl would drop the contents again).
            TyKind::Adt(a, args) if self.tcx.lang.boxed == Some(a) && args.len() == 1 && self.child(p, Proj::Deref).is_some() => {
                let c = self.child(p, Proj::Deref).unwrap();
                let free = match self.body.box_frees.iter().find(|x| x.0 == args[0]) {
                    Some((_, callee)) => {
                        let callee = callee.clone();
                        let ptr = self.tcx.intern(TyKind::RawPtr(Mutbl::Mut, args[0]));
                        let unit = self.tcx.unit();
                        let (pl, dl) = (self.temp(ptr, span), self.temp(unit, span));
                        let mut f = place.clone();
                        f.proj.push(Proj::Field(0));
                        let read = Stmt { kind: StmtKind::Assign(Place::local(pl), Rvalue::Use(Operand::Copy(f))), span };
                        let call = TermKind::Call { func: callee, args: vec![Operand::Move(Place::local(pl))], dest: Place::local(dl), target: Some(succ) };
                        let free = self.block(vec![read], call, span);
                        match self.state(p) {
                            (false, _) => succ,
                            (true, false) => free,
                            (true, true) => {
                                let t = test(self.flag[p as usize], free, succ);
                                self.block(Vec::new(), t, span)
                            }
                        }
                    }
                    // No entry: nothing moved out of the contents (sema
                    // makes one for each such move), so they are there
                    // exactly when the Box is (a `*b = v` gave them a path
                    // of their own: bug 19). The Box goes whole, by its
                    // own state.
                    None => {
                        let own = self.state(p);
                        let mut same = true;
                        self.mp.each_desc(c, |d| same &= self.state(d) == own);
                        if !same {
                            self.missing.get_or_insert(span);
                        }
                        return self.shallow(place, p, succ, span);
                    }
                };
                let mut q = place;
                q.proj.push(Proj::Deref);
                self.drop(q, c, free, span)
            }
            // A value with a Drop impl has no paths inside (moves::add): it
            // goes whole, by its own state, never field by field.
            TyKind::Adt(a, _) if self.tcx.adt(a).has_drop => self.shallow(place, p, succ, span),
            TyKind::Adt(a, args) if variant.is_some() || self.tcx.adt(a).variants.len() == 1 && self.child(p, Proj::Downcast(0)).is_none() => {
                // A struct, or one variant of an enum (already downcast).
                let v = variant.unwrap_or(0);
                let nf = self.tcx.adt(a).variants[v as usize].fields.len();
                let mut next = succ;
                for i in (0..nf as u32).rev() {
                    let t = self.tcx.field_ty(a, &args, v, i);
                    next = self.part(&place, p, Proj::Field(i), t, next, span);
                }
                next
            }
            TyKind::Adt(a, _) => {
                // An enum: switch on the variant. A variant something was
                // moved out of drops its fields one by one; any other, the
                // whole value.
                let whole = self.shallow(place.clone(), p, succ, span);
                let mut targets = Vec::new();
                for v in 0..self.tcx.adt(a).variants.len() as u32 {
                    let Some(c) = self.child(p, Proj::Downcast(v)) else { continue };
                    let mut q = place.clone();
                    q.proj.push(Proj::Downcast(v));
                    let entry = self.open(q, c, succ, span);
                    let discr = self.tcx.adt(a).variants[v as usize].discr;
                    targets.push(((discr as i32) as u32 as u64, entry));
                }
                let isz = self.tcx.intern(TyKind::Int(IntTy::Isize));
                let d = Local(self.body.locals.len() as u32);
                self.body.locals.push(LocalDecl { ty: isz, kind: LocalKind::Temp, mutable: false, name: None, span });
                let read = Stmt { kind: StmtKind::Assign(Place::local(d), Rvalue::Discriminant(place)), span };
                let sw = TermKind::SwitchInt { discr: Operand::Move(Place::local(d)), targets, otherwise: whole };
                let sw = self.block(vec![read], sw, span);
                // The discriminant is there only if the enum is.
                match self.state(p) {
                    (false, _) => succ,
                    (true, false) => sw,
                    (true, true) => {
                        let t = test(self.flag[p as usize], sw, succ);
                        self.block(Vec::new(), t, span)
                    }
                }
            }
            // No other type has parts with paths.
            _ => self.shallow(place, p, succ, span),
        }
    }

    /// The type of `place`, and the variant a trailing `Downcast` selects.
    fn place_ty(&mut self, place: &Place) -> (TyId, Option<u32>) {
        let mut t = self.body.locals[place.local.0 as usize].ty;
        let mut variant = None;
        for &e in &place.proj {
            let k = self.tcx.kind(t).clone();
            match (e, k) {
                (Proj::Deref, TyKind::Ref(_, x) | TyKind::RawPtr(_, x)) => t = x,
                (Proj::Deref, TyKind::Adt(a, args)) if self.tcx.lang.boxed == Some(a) && args.len() == 1 => t = args[0],
                (Proj::Field(i), TyKind::Tuple(ts)) => t = ts[i as usize],
                (Proj::Field(i), TyKind::Closure(c, args)) => t = self.tcx.upvar_tys(c, &args)[i as usize],
                (Proj::Field(i), TyKind::Adt(a, args)) => t = self.tcx.field_ty(a, &args, variant.unwrap_or(0), i),
                (Proj::Downcast(v), _) => {
                    variant = Some(v);
                    continue;
                }
                (Proj::ConstIndex { .. } | Proj::Index(_), TyKind::Array(x, _) | TyKind::Slice(x)) => t = x,
                _ => {}
            }
            variant = None;
        }
        (t, variant)
    }
}

#[cfg(test)]
mod tests {
    //! Each case runs, over every sequence of branch choices, the body as
    //! written with "ideal" drops (a `Drop` drops whatever parts of its
    //! place are initialized) and the elaborated body with codegen's (a
    //! `Drop` must find its whole place initialized). Both must drop the
    //! same objects in the same order, and leave the same ones. Each also
    //! runs with the init analysis skipped (flags for everything).

    use super::*;
    use crate::borrowck::testmir::parse;
    use crate::borrowck::{check, Config};
    use crate::diag::Level;
    use crate::ir::AggKind;
    use alloc::string::String;
    use std::format;

    #[derive(Clone, Debug, PartialEq)]
    enum V {
        Un,
        Int(u64),
        /// A `cond()` result: each switch on it takes the next choice.
        Unknown,
        /// A value of a type with `impl Drop` (testmir's `drop struct`).
        Obj(u32),
        Agg(u32, Vec<V>),
        /// A Box: its allocation and its contents (`Deref`).
        Box(u32, alloc::boxed::Box<V>),
        /// A Box's `ptr` (`copy (_b.0)`): passing it to a call frees it.
        Ptr(u32),
    }

    /// A freed allocation, in a trace (after its contents' drops).
    const FREE: u32 = 1 << 31;

    fn objs(v: &V, out: &mut Vec<u32>) -> bool {
        match v {
            V::Obj(i) => {
                out.push(*i);
                true
            }
            V::Box(i, c) => {
                let full = objs(c, out);
                out.push(*i | FREE);
                full
            }
            V::Agg(_, vs) => vs.iter().fold(true, |full, x| objs(x, out) && full),
            V::Un => false,
            _ => true,
        }
    }

    #[derive(Debug, PartialEq)]
    struct Trace {
        dropped: Vec<u32>,
        /// Passed to a call (the callee owns them) or returned.
        consumed: Vec<u32>,
        leaked: Vec<u32>,
        end: String,
    }

    struct Run<'a> {
        tcx: &'a Tcx,
        body: &'a Body,
        locals: Vec<V>,
        next: u32,
        choices: &'a [bool],
        used: usize,
        t: Trace,
    }

    impl Run<'_> {
        fn at<'v>(v: &'v mut V, proj: &[Proj]) -> &'v mut V {
            let Some((&e, rest)) = proj.split_first() else { return v };
            match (e, v) {
                (Proj::Field(i), V::Agg(_, vs)) => Run::at(&mut vs[i as usize], rest),
                (Proj::Downcast(_), v) => Run::at(v, rest),
                (Proj::Deref, V::Box(_, c)) => Run::at(c, rest),
                (Proj::ConstIndex { offset, min_length, from_end }, V::Agg(_, vs)) => {
                    let k = if from_end { min_length - offset } else { offset };
                    Run::at(&mut vs[k as usize], rest)
                }
                (e, v) => panic!("place {:?} into {:?}", e, v),
            }
        }
        fn get(&mut self, p: &Place) -> V {
            if let Some((&Proj::Field(0), base)) = p.proj.split_last() {
                if let V::Box(i, _) = Run::at(&mut self.locals[p.local.0 as usize], base) {
                    return V::Ptr(*i);
                }
            }
            Run::at(&mut self.locals[p.local.0 as usize], &p.proj).clone()
        }
        /// box_free: the Box holding allocation `i` is gone (what is left
        /// of its contents leaks).
        fn free(&mut self, i: u32) {
            fn kill(v: &mut V, i: u32, leaked: &mut Vec<u32>) -> bool {
                match v {
                    V::Box(j, c) if *j == i => {
                        objs(c, leaked);
                        *v = V::Un;
                        true
                    }
                    V::Box(_, c) => kill(c, i, leaked),
                    V::Agg(_, vs) => vs.iter_mut().any(|x| kill(x, i, leaked)),
                    _ => false,
                }
            }
            let mut locals = core::mem::take(&mut self.locals);
            let found = locals.iter_mut().any(|v| kill(v, i, &mut self.t.leaked));
            self.locals = locals;
            assert!(found, "free of allocation {} not in a Box", i);
            self.t.dropped.push(i | FREE);
        }
        fn set(&mut self, p: &Place, v: V) {
            // A write to a field of a Drop value: the value stays (opaque).
            for k in 0..p.proj.len() {
                if matches!(Run::at(&mut self.locals[p.local.0 as usize], &p.proj[..k]), V::Obj(_)) {
                    return;
                }
            }
            let slot = Run::at(&mut self.locals[p.local.0 as usize], &p.proj);
            let old = core::mem::replace(slot, v);
            objs(&old, &mut self.t.leaked);
        }
        fn operand(&mut self, o: &Operand) -> V {
            match o {
                Operand::Const(Const { kind: ConstKind::Int(k), .. }) => V::Int(*k),
                Operand::Const(_) => V::Int(0),
                Operand::Copy(p) => self.get(p),
                Operand::Move(p) => {
                    // A move of a value with parts leaves its place
                    // uninitialized; of a scalar, a copy.
                    let v = self.get(p);
                    if matches!(v, V::Agg(..) | V::Obj(_) | V::Box(..)) {
                        *Run::at(&mut self.locals[p.local.0 as usize], &p.proj) = V::Un;
                    }
                    v
                }
            }
        }
        fn rvalue(&mut self, rv: &Rvalue) -> V {
            match rv {
                Rvalue::Use(o) => self.operand(o),
                Rvalue::Aggregate(k, os) => {
                    let vs: Vec<V> = os.iter().map(|o| self.operand(o)).collect();
                    match k {
                        AggKind::Adt(a, _, _) if self.tcx.adt(*a).has_drop => {
                            self.next += 1;
                            V::Obj(self.next)
                        }
                        AggKind::Adt(_, v, _) => V::Agg(*v, vs),
                        _ => V::Agg(0, vs),
                    }
                }
                Rvalue::Discriminant(p) => match self.get(p) {
                    V::Agg(v, _) => V::Int(v as u64),
                    v => panic!("discriminant of {:?}", v),
                },
                _ => V::Int(0),
            }
        }
        /// A fresh argument of type `t` (`Param(n)` is `args[n]`, or opaque).
        fn arg(&mut self, t: TyId, args: &[TyId]) -> V {
            let tcx = self.tcx;
            match tcx.kind(t) {
                TyKind::Param(n) if (*n as usize) < args.len() => self.arg(args[*n as usize], &[]),
                TyKind::Adt(a, xs) if tcx.lang.boxed == Some(*a) => {
                    let x = xs[0];
                    self.next += 1;
                    let i = self.next;
                    V::Box(i, alloc::boxed::Box::new(self.arg(x, args)))
                }
                TyKind::Tuple(ts) => V::Agg(0, ts.iter().map(|&x| self.arg(x, args)).collect()),
                TyKind::Adt(a, xs) if !tcx.adt(*a).has_drop && tcx.adt(*a).variants.len() == 1 => {
                    let xs: Vec<TyId> = xs.clone();
                    let fs: Vec<TyId> = tcx.adt(*a).variants[0].fields.iter().map(|f| f.ty).collect();
                    V::Agg(0, fs.iter().map(|&f| self.arg(f, &xs)).collect())
                }
                _ if tcx.is_copy(t) => V::Int(0),
                _ => {
                    self.next += 1;
                    V::Obj(self.next)
                }
            }
        }
        /// Run from block 0; `elaborated`: drops must find their place whole.
        fn go(mut self, elaborated: bool) -> Result<Trace, String> {
            let body = self.body;
            for (i, d) in body.locals.iter().enumerate() {
                if d.kind == LocalKind::Arg {
                    self.locals[i] = self.arg(d.ty, &[]);
                }
            }
            let mut bb = 0usize;
            for _ in 0..400 {
                let b = &body.blocks[bb];
                for st in &b.stmts {
                    match &st.kind {
                        StmtKind::Assign(p, rv) => {
                            let v = self.rvalue(rv);
                            self.set(p, v);
                        }
                        StmtKind::StorageDead(l) => self.set(&Place::local(*l), V::Un),
                        _ => {}
                    }
                }
                bb = match &b.term.kind {
                    TermKind::Goto(t) | TermKind::Assert { target: t, .. } | TermKind::FalseEdge { real: t, .. } => t.0 as usize,
                    TermKind::SwitchInt { discr, targets, otherwise } => {
                        let k = match self.operand(discr) {
                            V::Int(k) => k,
                            V::Unknown => {
                                let Some(&c) = self.choices.get(self.used) else {
                                    self.t.end = String::from("out of choices");
                                    return Ok(self.t);
                                };
                                self.used += 1;
                                c as u64
                            }
                            v => panic!("switch on {:?}", v),
                        };
                        targets.iter().find(|x| x.0 == k).map_or(otherwise.0, |x| x.1 .0) as usize
                    }
                    TermKind::Call { func, args, dest, target } => {
                        for o in args {
                            match self.operand(o) {
                                V::Ptr(i) => self.free(i),
                                v => {
                                    objs(&v, &mut self.t.consumed);
                                }
                            }
                        }
                        let crate::ir::Callee::Fn(f) = func else { panic!() };
                        let ret = self.tcx.func(*f).ret;
                        let v = match self.tcx.kind(ret) {
                            TyKind::Bool => V::Unknown,
                            TyKind::Adt(a, _) if self.tcx.lang.boxed == Some(*a) => self.arg(ret, &[]),
                            TyKind::Adt(a, _) if self.tcx.adt(*a).has_drop => {
                                self.next += 1;
                                V::Obj(self.next)
                            }
                            _ => V::Int(0),
                        };
                        self.set(dest, v);
                        match target {
                            Some(t) => t.0 as usize,
                            None => {
                                self.t.end = String::from("diverged");
                                return Ok(self.t);
                            }
                        }
                    }
                    TermKind::Drop { place, target } => {
                        let v = self.get(place);
                        let whole = objs(&v, &mut self.t.dropped);
                        if elaborated && !whole {
                            return Err(format!("bb{}: drop of {:?}, not whole: {:?}", bb, place, v));
                        }
                        *Run::at(&mut self.locals[place.local.0 as usize], &place.proj) = V::Un;
                        target.0 as usize
                    }
                    TermKind::Return => {
                        let r = core::mem::replace(&mut self.locals[0], V::Un);
                        objs(&r, &mut self.t.consumed);
                        for v in core::mem::take(&mut self.locals) {
                            objs(&v, &mut self.t.leaked);
                        }
                        self.t.end = String::from("return");
                        return Ok(self.t);
                    }
                    TermKind::Unreachable => panic!("unreachable"),
                };
            }
            self.t.end = String::from("steps");
            Ok(self.t)
        }
    }

    fn run(tcx: &Tcx, body: &Body, choices: &[bool], elaborated: bool) -> Result<Trace, String> {
        let t = Trace { dropped: Vec::new(), consumed: Vec::new(), leaked: Vec::new(), end: String::new() };
        let r = Run { tcx, body, locals: vec![V::Un; body.locals.len()], next: 0, choices, used: 0, t };
        r.go(elaborated)
    }

    /// Elaborate every body of `src` (with and without the analysis) and
    /// compare runs. Returns, per body, the elaborated body's drop count.
    fn case(src: &str) -> Vec<usize> {
        let mut c = parse(src);
        let mut drops = Vec::new();
        for i in 0..c.bodies.len() {
            for fallback in [false, true] {
                let orig = c.bodies[i].clone();
                let cfg = Config { max_flow_bytes: if fallback { 0 } else { 96 * 1024 }, ..Config::default() };
                let out = check(&c.tcx, &orig, &cfg);
                assert!(!out.diags.iter().any(|d| d.level == Level::Error), "body {}: {:?}", i, out.diags);
                let mut el = orig.clone();
                assert!(elaborate(&mut c.tcx, &mut el, &out.drops).is_none(), "body {}: no box_free", i);
                for k in 0..=6usize {
                    for bits in 0..1u32 << k {
                        let ch: Vec<bool> = (0..k).map(|j| bits >> j & 1 != 0).collect();
                        let want = run(&c.tcx, &orig, &ch, false).unwrap();
                        let got = run(&c.tcx, &el, &ch, true).unwrap_or_else(|e| panic!("body {} fallback {} {:?}: {}\n{:#?}", i, fallback, ch, e, el.blocks));
                        assert_eq!(got, want, "body {} fallback {} choices {:?}\n{:#?}", i, fallback, ch, el.blocks);
                    }
                }
                if !fallback {
                    drops.push(el.blocks.iter().filter(|b| matches!(b.term.kind, TermKind::Drop { .. })).count());
                }
            }
        }
        drops
    }

    const DECLS: &str = "
drop struct D { i32 }
struct P { D, D }
fn cond() -> bool;
fn sink(D);
fn make() -> D;
";

    const BOX_DECLS: &str = "
drop struct D { i32 }
struct P { D, D }
drop struct Box { *mut T }
fn new_box() -> Box<P>;
fn free(*mut P);
fn cond() -> bool;
fn sink(D);
fn sinkp(P);
";

    #[test]
    fn box_contents_moved() {
        // M5 5b: a Box whose contents were moved out: wholly (box_free
        // only), partly (the other field, then box_free), maybe (a flag
        // between the whole drop and box_free), re-initialized (the whole
        // drop again), and not at all (the whole drop).
        let src = format!(
            "{BOX_DECLS}
fn whole() -> () {{
    user _1: Box<P>;
    temp _2: ();
    box_free P = free;
    bb0: {{
        _1 = new_box() -> bb1;
    }}
    bb1: {{
        _2 = sinkp(move (*_1)) -> bb2;
    }}
    bb2: {{
        drop(_1) -> bb3;
    }}
    bb3: {{
        _0 = const ();
        return;
    }}
}}
fn part() -> () {{
    user _1: Box<P>;
    temp _2: ();
    box_free P = free;
    bb0: {{
        _1 = new_box() -> bb1;
    }}
    bb1: {{
        _2 = sink(move (*_1).0) -> bb2;
    }}
    bb2: {{
        drop(_1) -> bb3;
    }}
    bb3: {{
        _0 = const ();
        return;
    }}
}}
fn maybe() -> () {{
    user _1: Box<P>;
    temp _2: bool;
    temp _3: ();
    box_free P = free;
    bb0: {{
        _1 = new_box() -> bb1;
    }}
    bb1: {{
        _2 = cond() -> bb2;
    }}
    bb2: {{
        switchInt(copy _2) -> [0: bb4, otherwise: bb3];
    }}
    bb3: {{
        _3 = sink(move (*_1).1) -> bb4;
    }}
    bb4: {{
        drop(_1) -> bb5;
    }}
    bb5: {{
        _0 = const ();
        return;
    }}
}}
fn reinit() -> () {{
    user mut _1: Box<P>;
    temp _2: ();
    temp _3: D;
    temp _4: D;
    box_free P = free;
    bb0: {{
        _1 = new_box() -> bb1;
    }}
    bb1: {{
        _2 = sinkp(move (*_1)) -> bb2;
    }}
    bb2: {{
        _3 = D {{ const 1 }};
        _4 = D {{ const 2 }};
        (*_1) = P {{ move _3, move _4 }};
        drop(_1) -> bb3;
    }}
    bb3: {{
        _0 = const ();
        return;
    }}
}}
fn kept() -> () {{
    user _1: Box<P>;
    bb0: {{
        _1 = new_box() -> bb1;
    }}
    bb1: {{
        drop(_1) -> bb2;
    }}
    bb2: {{
        _0 = const ();
        return;
    }}
}}"
        );
        // Drops left: whole none, part one (`(*_1).1`), maybe the
        // conditional whole drop and the other field, reinit and kept the
        // whole Box.
        assert_eq!(case(&src), [0, 1, 2, 1, 1]);
    }

    #[test]
    fn box_contents_assigned() {
        // Bug 19: `*b = 7`, then `b` moved on one branch. The contents have
        // a path of their own (the assignment) and the drop of `b` opens,
        // but nothing was moved out of them (no box_free): the Box goes
        // whole, by its flag.
        let src = format!(
            "{BOX_DECLS}
fn new_boxi() -> Box<i32>;
fn assigned() -> () {{
    user mut _1: Box<i32>;
    user _2: Box<i32>;
    temp _3: bool;
    bb0: {{
        _1 = new_boxi() -> bb1;
    }}
    bb1: {{
        (*_1) = const 7;
        _3 = cond() -> bb2;
    }}
    bb2: {{
        switchInt(copy _3) -> [0: bb4, otherwise: bb3];
    }}
    bb3: {{
        _2 = move _1;
        drop(_2) -> bb4;
    }}
    bb4: {{
        drop(_1) -> bb5;
    }}
    bb5: {{
        _0 = const ();
        return;
    }}
}}"
        );
        assert_eq!(case(&src), [2]);
    }

    #[test]
    fn box_free_missing() {
        // Without a box_frees entry the elaboration is incomplete: the body
        // is rejected (sema's to provide one), never dropped twice.
        let src = format!(
            "{BOX_DECLS}
fn whole() -> () {{
    user _1: Box<P>;
    temp _2: ();
    bb0: {{
        _1 = new_box() -> bb1;
    }}
    bb1: {{
        _2 = sinkp(move (*_1)) -> bb2;
    }}
    bb2: {{
        drop(_1) -> bb3;
    }}
    bb3: {{
        _0 = const ();
        return;
    }}
}}"
        );
        let mut c = parse(&src);
        let mut b = c.bodies.pop().unwrap();
        let d = crate::borrowck::check_and_elaborate(&mut c.tcx, &mut b);
        assert!(d.iter().any(|d| d.level == Level::Error && d.code.is_none()), "{:?}", d);
    }

    #[test]
    fn marker_length_array_rejected() {
        // 3.9: a partly moved `[D; N]` with N a const parameter (length
        // LENP + 0) isn't elaborated per element: the body is rejected.
        let src = format!(
            "{DECLS}
fn f([D; 4294901760]) -> () {{
    temp _2: ();
    bb0: {{
        _2 = sink(move _1[0 of 4294901760]) -> bb1;
    }}
    bb1: {{
        drop(_1) -> bb2;
    }}
    bb2: {{
        _0 = const ();
        return;
    }}
}}"
        );
        assert_eq!(crate::ty::LENP, 4294901760);
        let mut c = parse(&src);
        let mut b = c.bodies.pop().unwrap();
        let d = crate::borrowck::check_and_elaborate(&mut c.tcx, &mut b);
        assert!(d.iter().any(|d| d.level == Level::Error && d.code.is_none()), "{:?}", d);
    }

    #[test]
    fn whole_values() {
        // Conditional (moved on one branch), Static (reassigned), Dead
        // (dropped already); an argument moved on one branch; a value
        // replaced in a loop (drop before each assignment).
        let src = format!(
            "{DECLS}
fn a() -> () {{
    user mut _1: D;
    temp _2: bool;
    temp _3: ();
    bb0: {{
        _1 = D {{ const 1 }};
        _2 = cond() -> bb1;
    }}
    bb1: {{
        switchInt(copy _2) -> [0: bb3, otherwise: bb2];
    }}
    bb2: {{
        _3 = sink(move _1) -> bb3;
    }}
    bb3: {{
        drop(_1) -> bb4;
    }}
    bb4: {{
        _1 = D {{ const 2 }};
        drop(_1) -> bb5;
    }}
    bb5: {{
        drop(_1) -> bb6;
    }}
    bb6: {{
        _0 = const ();
        return;
    }}
}}
fn b(D) -> () {{
    temp _2: bool;
    temp _3: ();
    bb0: {{
        _2 = cond() -> bb1;
    }}
    bb1: {{
        switchInt(copy _2) -> [0: bb3, otherwise: bb2];
    }}
    bb2: {{
        _3 = sink(move _1) -> bb3;
    }}
    bb3: {{
        drop(_1) -> bb4;
    }}
    bb4: {{
        _0 = const ();
        return;
    }}
}}
fn c() -> () {{
    user mut _1: D;
    temp _2: bool;
    temp _3: ();
    temp _4: bool;
    bb0: {{
        _4 = cond() -> bb1;
    }}
    bb1: {{
        switchInt(copy _4) -> [0: bb3, otherwise: bb2];
    }}
    bb2: {{
        _1 = make() -> bb3;
    }}
    bb3: {{
        _2 = cond() -> bb4;
    }}
    bb4: {{
        switchInt(copy _2) -> [0: bb7, otherwise: bb5];
    }}
    bb5: {{
        drop(_1) -> bb6;
    }}
    bb6: {{
        _1 = D {{ const 3 }};
        goto -> bb3;
    }}
    bb7: {{
        drop(_1) -> bb8;
    }}
    bb8: {{
        _0 = const ();
        return;
    }}
}}"
        );
        // a: the Dead drop is gone; c: both drops conditional (two
        // `Drop`s remain behind flag tests).
        assert_eq!(case(&src), [2, 1, 2]);
    }

    #[test]
    fn parts() {
        // A struct with a field moved out (always, then on one branch); a
        // struct maybe initialized at all with a field moved; Option<D>
        // with its payload moved on one branch; an array with an element
        // moved; a loop back to block 0.
        let src = format!(
            "{DECLS}
fn a() -> () {{
    user _1: P;
    user _2: P;
    temp _3: ();
    temp _4: bool;
    temp _5: D;
    temp _6: D;
    bb0: {{
        _5 = D {{ const 1 }};
        _6 = D {{ const 2 }};
        _1 = P {{ move _5, move _6 }};
        _3 = sink(move _1.0) -> bb1;
    }}
    bb1: {{
        _5 = D {{ const 3 }};
        _6 = D {{ const 4 }};
        _2 = P {{ move _5, move _6 }};
        _4 = cond() -> bb2;
    }}
    bb2: {{
        switchInt(copy _4) -> [0: bb4, otherwise: bb3];
    }}
    bb3: {{
        _3 = sink(move _2.1) -> bb4;
    }}
    bb4: {{
        drop(_2) -> bb5;
    }}
    bb5: {{
        drop(_1) -> bb6;
    }}
    bb6: {{
        _0 = const ();
        return;
    }}
}}
fn b() -> () {{
    user _1: P;
    temp _2: bool;
    temp _3: ();
    temp _4: D;
    temp _5: D;
    bb0: {{
        _2 = cond() -> bb1;
    }}
    bb1: {{
        switchInt(copy _2) -> [0: bb5, otherwise: bb2];
    }}
    bb2: {{
        _4 = D {{ const 1 }};
        _5 = D {{ const 2 }};
        _1 = P {{ move _4, move _5 }};
        _2 = cond() -> bb3;
    }}
    bb3: {{
        switchInt(copy _2) -> [0: bb5, otherwise: bb4];
    }}
    bb4: {{
        _3 = sink(move _1.1) -> bb5;
    }}
    bb5: {{
        drop(_1) -> bb6;
    }}
    bb6: {{
        _0 = const ();
        return;
    }}
}}
fn c() -> () {{
    user _1: Option<D>;
    temp _2: isize;
    temp _3: bool;
    temp _4: ();
    temp _5: D;
    temp _6: bool;
    bb0: {{
        _6 = cond() -> bb1;
    }}
    bb1: {{
        switchInt(copy _6) -> [0: bb2, otherwise: bb3];
    }}
    bb2: {{
        _1 = Option::0;
        goto -> bb4;
    }}
    bb3: {{
        _5 = D {{ const 1 }};
        _1 = Option::1(move _5);
        goto -> bb4;
    }}
    bb4: {{
        _3 = cond() -> bb5;
    }}
    bb5: {{
        switchInt(copy _3) -> [0: bb8, otherwise: bb6];
    }}
    bb6: {{
        _2 = discriminant(_1);
        switchInt(move _2) -> [1: bb7, otherwise: bb8];
    }}
    bb7: {{
        _4 = sink(move (_1 as 1).0) -> bb8;
    }}
    bb8: {{
        drop(_1) -> bb9;
    }}
    bb9: {{
        _0 = const ();
        return;
    }}
}}
fn d() -> () {{
    user _1: [D; 3];
    temp _2: ();
    temp _3: D;
    temp _4: D;
    temp _5: D;
    bb0: {{
        _3 = D {{ const 1 }};
        _4 = D {{ const 2 }};
        _5 = D {{ const 3 }};
        _1 = [move _3, move _4, move _5];
        _2 = sink(move _1[1 of 3]) -> bb1;
    }}
    bb1: {{
        drop(_1) -> bb2;
    }}
    bb2: {{
        _0 = const ();
        return;
    }}
}}
fn e() -> () {{
    user mut _1: D;
    temp _2: bool;
    bb0: {{
        _2 = cond() -> bb1;
    }}
    bb1: {{
        switchInt(copy _2) -> [0: bb3, otherwise: bb2];
    }}
    bb2: {{
        _1 = make() -> bb3;
    }}
    bb3: {{
        _2 = cond() -> bb4;
    }}
    bb4: {{
        switchInt(copy _2) -> [0: bb6, otherwise: bb5];
    }}
    bb5: {{
        drop(_1) -> bb0;
    }}
    bb6: {{
        drop(_1) -> bb7;
    }}
    bb7: {{
        _0 = const ();
        return;
    }}
}}"
        );
        // a: _2's field 0 static, field 1 conditional; _1's field 1 static.
        // b: both fields conditional. c: the payload conditional, the
        // whole enum otherwise. d: elements 0 and 2. e: two conditional
        // drops, one jumping back to block 0.
        assert_eq!(case(&src), [3, 2, 2, 2, 2]);
    }

    #[test]
    fn false_edges() {
        // A false edge into a block that drops: the original runs take
        // the real edge; after elaboration none is left.
        let src = format!(
            "{DECLS}
fn a() -> () {{
    user mut _1: D;
    temp _2: bool;
    temp _3: ();
    bb0: {{
        _1 = D {{ const 1 }};
        _2 = cond() -> bb1;
    }}
    bb1: {{
        switchInt(copy _2) -> [0: bb2, otherwise: bb3];
    }}
    bb2: {{
        falseEdge -> [real: bb4, imaginary: bb3];
    }}
    bb3: {{
        _3 = sink(move _1) -> bb4;
    }}
    bb4: {{
        drop(_1) -> bb5;
    }}
    bb5: {{
        _0 = const ();
        return;
    }}
}}"
        );
        assert_eq!(case(&src), [1]);
        let mut c = parse(&src);
        let out = check(&c.tcx, &c.bodies[0], &Config::default());
        let mut el = c.bodies[0].clone();
        elaborate(&mut c.tcx, &mut el, &out.drops);
        assert!(!el.blocks.iter().any(|b| matches!(b.term.kind, TermKind::FalseEdge { .. })));
        assert!(matches!(el.blocks[2].term.kind, TermKind::Goto(Bb(4))));
    }

    #[test]
    fn false_edge_only_pruned() {
        // A block reached only by an imaginary edge (an arm after an
        // irrefutable one): borrowck sees its move (the drop after is
        // conditional), elaboration removes it, and the drop is then of a
        // value always there; the blocks after it are renumbered.
        let src = format!(
            "{DECLS}
fn a() -> () {{
    user mut _1: D;
    temp _2: ();
    bb0: {{
        _1 = D {{ const 1 }};
        falseEdge -> [real: bb2, imaginary: bb1];
    }}
    bb1: {{
        _2 = sink(move _1) -> bb2;
    }}
    bb2: {{
        drop(_1) -> bb3;
    }}
    bb3: {{
        _0 = const ();
        return;
    }}
}}"
        );
        let mut c = parse(&src);
        let out = check(&c.tcx, &c.bodies[0], &Config::default());
        let mut el = c.bodies[0].clone();
        elaborate(&mut c.tcx, &mut el, &out.drops);
        let n = el.blocks.len();
        assert!(!el.blocks.iter().any(|b| matches!(&b.term.kind, TermKind::Call { func: crate::ir::Callee::Fn(_), args, .. } if !args.is_empty())), "the imaginary arm is gone");
        for b in &el.blocks {
            crate::ir::build::for_succs(&b.term.kind, |s| assert!((s.0 as usize) < n, "a successor out of range"));
        }
        assert!(matches!(el.blocks[0].term.kind, TermKind::Goto(Bb(1))));
        assert_eq!(case(&src), [1]);
    }

    #[test]
    fn field_assigned() {
        // A field of a value with a Drop impl assigned, then the value
        // moved on one branch: no path inside it (rustc's
        // InteriorOfTypeWithDestructor), so its drop stays conditional on
        // its own flag; an open drop would drop only the fields (the
        // fuzzer's wrong-output-dropflag-field-assign). a: the field
        // assigned first; b: on the other branch; c: a field of a field
        // (N { W { D, i32 } }, N with Drop); d: a tuple's Copy field and
        // the field of its D.
        let src = format!(
            "{DECLS}
struct W {{ D, i32 }}
drop struct N {{ W }}
fn sink_n(N);
fn sink_t((D, i32));
fn a() -> () {{
    user mut _1: D;
    temp _2: bool;
    temp _3: ();
    bb0: {{
        _1 = D {{ const 1 }};
        _1.0 = const 5;
        _2 = cond() -> bb1;
    }}
    bb1: {{
        switchInt(copy _2) -> [0: bb3, otherwise: bb2];
    }}
    bb2: {{
        _3 = sink(move _1) -> bb3;
    }}
    bb3: {{
        drop(_1) -> bb4;
    }}
    bb4: {{
        _0 = const ();
        return;
    }}
}}
fn b() -> () {{
    user mut _1: D;
    temp _2: bool;
    temp _3: ();
    bb0: {{
        _1 = D {{ const 1 }};
        _2 = cond() -> bb1;
    }}
    bb1: {{
        switchInt(copy _2) -> [0: bb3, otherwise: bb2];
    }}
    bb2: {{
        _1.0 = const 5;
        goto -> bb4;
    }}
    bb3: {{
        _3 = sink(move _1) -> bb4;
    }}
    bb4: {{
        drop(_1) -> bb5;
    }}
    bb5: {{
        _0 = const ();
        return;
    }}
}}
fn c() -> () {{
    user mut _1: N;
    temp _2: bool;
    temp _3: ();
    temp _4: D;
    temp _5: W;
    bb0: {{
        _4 = D {{ const 1 }};
        _5 = W {{ move _4, const 2 }};
        _1 = N {{ move _5 }};
        _1.0.1 = const 5;
        _2 = cond() -> bb1;
    }}
    bb1: {{
        switchInt(copy _2) -> [0: bb3, otherwise: bb2];
    }}
    bb2: {{
        _3 = sink_n(move _1) -> bb3;
    }}
    bb3: {{
        drop(_1) -> bb4;
    }}
    bb4: {{
        _0 = const ();
        return;
    }}
}}
fn d() -> () {{
    user mut _1: (D, i32);
    temp _2: bool;
    temp _3: ();
    temp _4: D;
    bb0: {{
        _4 = D {{ const 1 }};
        _1 = (move _4, const 2);
        _1.1 = const 5;
        _1.0.0 = const 6;
        _2 = cond() -> bb1;
    }}
    bb1: {{
        switchInt(copy _2) -> [0: bb3, otherwise: bb2];
    }}
    bb2: {{
        _3 = sink_t(move _1) -> bb3;
    }}
    bb3: {{
        drop(_1) -> bb4;
    }}
    bb4: {{
        _0 = const ();
        return;
    }}
}}"
        );
        // Each a single conditional drop; d's open drop has one Drop
        // left, for its `D`.
        assert_eq!(case(&src), [1, 1, 1, 1]);
    }

    #[test]
    fn generic() {
        // A generic body: a `T` argument moved on one branch, and a
        // Pair<T, D> with its `T` moved (open: the `D` field still drops).
        let src = format!(
            "{DECLS}
struct Q {{ T, U }}
fn use_t(T);
fn a(T, Q<T, D>) -> () {{
    temp _3: bool;
    temp _4: ();
    bb0: {{
        _3 = cond() -> bb1;
    }}
    bb1: {{
        switchInt(copy _3) -> [0: bb3, otherwise: bb2];
    }}
    bb2: {{
        _4 = use_t(move _1) -> bb3;
    }}
    bb3: {{
        _4 = use_t(move _2.0) -> bb4;
    }}
    bb4: {{
        drop(_2) -> bb5;
    }}
    bb5: {{
        drop(_1) -> bb6;
    }}
    bb6: {{
        _0 = const ();
        return;
    }}
}}"
        );
        assert_eq!(case(&src), [2]);
    }
}
