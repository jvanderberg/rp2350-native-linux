//! Range facts: which bounds and overflow checks can't fail (plan M4,
//! gap 2). The cheap subset, by a walk backward from the check:
//!
//! - a loop's own condition: `for i in a..b` and `while i < n`, the
//!   switch on `i < b` that the body's block is the true edge of;
//! - a bounds check already passed on the way (`a[i]` twice);
//! - `x % n` and `x & M` (x < n, x <= M);
//! - `j > 0` and `j != 0` for `j - 1`, and `i < anything` for `i + 1`.
//!
//! The walk follows the index back through its copies, statement by
//! statement, then into the block's one predecessor, where the edge into
//! the block may carry a fact about it. At a block with several
//! predecessors it stops, unless the value it follows is defined once in
//! the body: then the value wherever it is read is what that definition
//! made, and the walk goes on from the definition. That is sound only for
//! bounds that never change, so a bound is a constant, a local that
//! never changes once made (a parameter never assigned, or a local
//! defined once in a block that runs at most once a call), or the length
//! of a slice such a local points at (through reborrows and copies, each
//! defined once): [`Bound`].
//! Every fact is about unsigned values (a query is only made for those,
//! and a compare of x is of x's type).

use alloc::vec;
use alloc::vec::Vec;

use crate::codegen::regalloc::{stmt_events, successors, term_events, Ev};
use crate::ir::*;

const NONE: u32 = u32::MAX;
const MANY: u32 = u32::MAX - 1;
/// a local whose address is taken (or written in part): never followed
const ADDR: u32 = u32::MAX - 2;
/// the statement index of a definition by a call
const CALL: u32 = u32::MAX;
/// the walk's limit, in blocks
const STEPS: u32 = 48;

/// A bound that is the same wherever the body reads it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Bound {
    K(u64),
    /// a local that never changes once made ([`Facts::once`], or a
    /// parameter never assigned), its address never taken
    Loc(Local),
    /// the length of what such a local points at
    Len(Local),
}

/// What is to be shown of an unsigned x.
#[derive(Clone, Copy)]
pub enum Q {
    /// x < bound (an index)
    Lt(Bound),
    /// x >= c (x - c can't wrap)
    Ge(u64),
    /// x < the type's largest value, this (x + 1 can't wrap)
    NotMax(u64),
}

pub struct Facts<'a> {
    body: &'a Body,
    /// per block: its one predecessor, or NONE or MANY
    pred: Vec<u32>,
    /// per local: (block, statement) of its one definition (statement
    /// CALL: the block's call), (NONE, 0) for none, (MANY, 0) for more,
    /// (ADDR, 0) if its address is taken (a write through it can be
    /// anywhere)
    def: Vec<(u32, u32)>,
}

fn plain(o: &Operand) -> Option<Local> {
    match o {
        Operand::Copy(p) | Operand::Move(p) if p.proj.is_empty() => Some(p.local),
        _ => None,
    }
}

fn konst(o: &Operand) -> Option<u64> {
    match o {
        Operand::Const(Const { kind: ConstKind::Int(v), .. }) => Some(*v),
        _ => None,
    }
}

impl<'a> Facts<'a> {
    #[inline(never)]
    pub fn new(body: &'a Body) -> Facts<'a> {
        let mut def = vec![(NONE, 0); body.locals.len()];
        let mut pred = vec![NONE; body.blocks.len()];
        let note = |def: &mut Vec<(u32, u32)>, l: Local, e: Ev, at: (u32, u32)| {
            let d = &mut def[l.0 as usize];
            match e {
                Ev::Use => {}
                Ev::Addr => *d = (ADDR, 0),
                Ev::Def if d.0 == NONE => *d = at,
                Ev::Def if d.0 != ADDR => *d = (MANY, 0),
                Ev::Def => {}
            }
        };
        for (bi, b) in body.blocks.iter().enumerate() {
            for (si, s) in b.stmts.iter().enumerate() {
                stmt_events(s, &mut |l, e| note(&mut def, l, e, (bi as u32, si as u32)));
            }
            // a call's result: (block, CALL)
            term_events(&b.term, &mut |l, e| note(&mut def, l, e, (bi as u32, CALL)));
            for t in successors(&b.term) {
                let p = &mut pred[t.0 as usize];
                *p = if *p == NONE { bi as u32 } else { MANY };
            }
        }
        // the entry is entered from outside as well: NONE stays NONE
        if let Some(p) = pred.first_mut().filter(|p| **p != NONE) {
            *p = MANY;
        }
        Facts { body, pred, def }
    }

    /// The one definition's right side; None for a parameter never
    /// assigned. Err: neither.
    fn def_of(&self, l: Local) -> Result<Option<&'a Rvalue>, ()> {
        match self.def[l.0 as usize] {
            (NONE, _) if (1..=self.body.arg_count as usize).contains(&(l.0 as usize)) => Ok(None),
            (b, s) if b < ADDR && s != CALL => match &self.body.blocks[b as usize].stmts[s as usize].kind {
                StmtKind::Assign(_, rv) => Ok(Some(rv)),
                _ => Err(()),
            },
            _ => Err(()),
        }
    }

    /// o as a [`Bound`], if it is one.
    pub fn bound(&self, o: &Operand) -> Option<Bound> {
        if let Some(v) = konst(o) {
            return Some(Bound::K(v));
        }
        let mut l = plain(o)?;
        for _ in 0..8 {
            match self.def_of(l).ok()? {
                None => return Some(Bound::Loc(l)),
                Some(Rvalue::Use(o)) => match konst(o) {
                    Some(v) => return Some(Bound::K(v)),
                    None => l = plain(o)?,
                },
                Some(Rvalue::Len(q)) if q.proj == [Proj::Deref] => return self.root(q.local).map(Bound::Len),
                _ => return self.once(l).then_some(Bound::Loc(l)),
            }
        }
        None
    }

    /// The parameter a pointer is a reborrow or copy of.
    fn root(&self, mut p: Local) -> Option<Local> {
        for _ in 0..8 {
            p = match self.def_of(p).ok()? {
                None => return Some(p),
                Some(Rvalue::Ref(_, q)) if q.proj == [Proj::Deref] => q.local,
                Some(Rvalue::Use(o)) => plain(o)?,
                _ => return self.once(p).then_some(p),
            };
        }
        None
    }

    /// Whether l is defined once in a block that runs at most once a call
    /// (its one-predecessor chain goes back to an entry nothing jumps
    /// to): then it never changes once made, as a parameter.
    fn once(&self, l: Local) -> bool {
        let mut b = self.def[l.0 as usize].0;
        for _ in 0..64 {
            if b >= ADDR {
                return false;
            }
            if b == 0 {
                return self.pred[0] == NONE;
            }
            b = self.pred[b as usize];
        }
        false
    }

    /// Whether q holds of x just before statement k of block b (k past the
    /// last: before the terminator).
    pub fn holds(&self, b: usize, k: usize, x: &Operand, q: Q) -> bool {
        let Some(mut x) = plain(x) else { return konst(x).is_some_and(|v| implies_k(v, q)) };
        let (mut b, mut k) = (b, k);
        // the switched value on the edge the walk came in by, and what it
        // was there
        let mut sw: Option<(Local, bool)> = None;
        for _ in 0..STEPS {
            if self.def[x.0 as usize].0 == ADDR {
                return false;
            }
            let blk = &self.body.blocks[b];
            while k > 0 {
                k -= 1;
                let StmtKind::Assign(p, rv) = &blk.stmts[k].kind else { continue };
                if sw.is_some_and(|(d, _)| d == p.local) {
                    sw = None;
                }
                if p.local != x {
                    continue;
                }
                let fact = match rv {
                    Rvalue::Use(o) => match (plain(o), konst(o)) {
                        (Some(y), _) if self.def[y.0 as usize].0 != ADDR => {
                            x = y;
                            continue;
                        }
                        (_, Some(v)) => return implies_k(v, q),
                        _ => return false,
                    },
                    // (a divisor of 0 panics first)
                    Rvalue::BinOp(BinOp::Rem, _, c) => self.bound(c).map(Q::Lt),
                    Rvalue::BinOp(BinOp::BitAnd, _, c) => konst(c).and_then(|m| m.checked_add(1)).map(|m| Q::Lt(Bound::K(m))),
                    _ => None,
                };
                return fact.is_some_and(|f| implies(f, q));
            }
            let mut p = self.pred[b];
            if p >= MANY && b > 0 {
                p = self.feasible(b, sw);
            }
            if p >= MANY {
                // defined once: on from the definition
                match self.def[x.0 as usize] {
                    (db, ds) if db < ADDR && ds != CALL => {
                        b = db as usize;
                        k = ds as usize + 1;
                        sw = None;
                        continue;
                    }
                    _ => return false,
                }
            }
            let pb = &self.body.blocks[p as usize];
            sw = switched(pb, Bb(b as u32));
            match &pb.term.kind {
                TermKind::Call { dest, .. } if dest.local == x => return false,
                _ => {}
            }
            if self.edge(p, Bb(b as u32), x).is_some_and(|f| implies(f, q)) {
                return true;
            }
            b = p as usize;
            k = pb.stmts.len();
        }
        false
    }

    /// Of the predecessors of block b, the one that can reach it, given
    /// that the switched value sw is what it was (`&&` and `||`: the
    /// others are blocks setting it to the other constant, then a goto);
    /// MANY if more can.
    fn feasible(&self, b: usize, sw: Option<(Local, bool)>) -> u32 {
        let Some((d, t)) = sw else { return MANY };
        let mut only = MANY;
        for (i, pb) in self.body.blocks.iter().enumerate() {
            if !successors(&pb.term).contains(&Bb(b as u32)) {
                continue;
            }
            let other = matches!(pb.term.kind, TermKind::Goto(_))
                && matches!(last(pb), Some((q, Rvalue::Use(o))) if q.local == d && konst(o).is_some_and(|v| (v != 0) != t));
            if !other {
                if only != MANY {
                    return MANY;
                }
                only = i as u32;
            }
        }
        only
    }

    /// What the edge from block pb into `to` says of x.
    fn edge(&self, pi: u32, to: Bb, x: Local) -> Option<Q> {
        let pb = &self.body.blocks[pi as usize];
        // o is x at the end of pb: x itself, or a copy of it made in pb
        // (`t = copy i; .. Lt(move t, n)`: the left side is read first)
        // with x unchanged since
        let is_x = |o: &Operand| {
            let Some(y) = plain(o) else { return false };
            if y == x {
                return true;
            }
            let (db, ds) = self.def[y.0 as usize];
            db == pi
                && ds != CALL
                && matches!(&pb.stmts[ds as usize].kind, StmtKind::Assign(_, Rvalue::Use(c)) if plain(c) == Some(x))
                && !pb.stmts[ds as usize..].iter().any(|s| matches!(&s.kind, StmtKind::Assign(p, _) if p.local == x))
        };
        match &pb.term.kind {
            TermKind::Assert { expected: true, msg: AssertKind::Bounds { len, index }, target, .. } if *target == to && plain(index) == Some(x) => {
                self.bound(len).map(Q::Lt)
            }
            TermKind::SwitchInt { .. } => {
                let (d, truth) = switched(pb, to)?;
                let (dp, Rvalue::BinOp(op, l, r)) = last(pb)? else { return None };
                if dp.local != d {
                    return None;
                }
                // as lo < hi (strict) or lo <= hi
                let (strict, lo, hi) = match (op, truth) {
                    (BinOp::Lt, true) | (BinOp::Ge, false) => (true, l, r),
                    (BinOp::Le, true) | (BinOp::Gt, false) => (false, l, r),
                    (BinOp::Gt, true) | (BinOp::Le, false) => (true, r, l),
                    (BinOp::Ge, true) | (BinOp::Lt, false) => (false, r, l),
                    (BinOp::Ne, true) | (BinOp::Eq, false) if is_x(l) && konst(r) == Some(0) => return Some(Q::Ge(1)),
                    _ => return None,
                };
                if is_x(lo) {
                    return match (self.bound(hi)?, strict) {
                        (b, true) => Some(Q::Lt(b)),
                        (Bound::K(c), false) => c.checked_add(1).map(|c| Q::Lt(Bound::K(c))),
                        _ => None,
                    };
                }
                if is_x(hi) {
                    // x > lo >= 0
                    return Some(Q::Ge(konst(lo).unwrap_or(0).saturating_add(strict as u64)));
                }
                None
            }
            _ => None,
        }
    }
}

/// A block's last statement but storage markers, if it assigns a local.
fn last(pb: &Block) -> Option<(&Place, &Rvalue)> {
    match &pb.stmts.iter().rev().find(|s| !matches!(s.kind, StmtKind::StorageLive(_) | StmtKind::StorageDead(_) | StmtKind::Nop))?.kind {
        StmtKind::Assign(p, rv) if p.proj.is_empty() => Some((p, rv)),
        _ => None,
    }
}

/// A switch on a plain local with one target of 0 or 1: the local and
/// whether it is nonzero on the edge into `to`.
fn switched(pb: &Block, to: Bb) -> Option<(Local, bool)> {
    let TermKind::SwitchInt { discr, targets, otherwise } = &pb.term.kind else { return None };
    match targets[..] {
        [(v, t)] if (t == to) != (*otherwise == to) && v <= 1 => Some((plain(discr)?, (t == to) == (v == 1))),
        _ => None,
    }
}

/// Whether the fact f answers q.
fn implies(f: Q, q: Q) -> bool {
    match (f, q) {
        (Q::Lt(Bound::K(a)), Q::Lt(Bound::K(b))) => a <= b,
        (Q::Lt(a), Q::Lt(b)) => a == b,
        // x < a <= max; a bound that isn't a constant is a value of x's type
        (Q::Lt(Bound::K(a)), Q::NotMax(m)) => a <= m,
        (Q::Lt(_), Q::NotMax(_)) => true,
        (Q::Ge(a), Q::Ge(b)) => a >= b,
        _ => false,
    }
}

/// Whether the constant v answers q.
fn implies_k(v: u64, q: Q) -> bool {
    match q {
        Q::Lt(Bound::K(b)) => v < b,
        Q::Ge(c) => v >= c,
        Q::NotMax(m) => v < m,
        _ => false,
    }
}
