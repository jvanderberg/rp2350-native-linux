//! A gen/kill dataflow framework over a `Body`, forward or backward, with
//! a worklist over blocks and union as the join (plan 5.1, 5.2). Every
//! analysis borrowck needs is gen/kill: its effects are `gen`/`kill` calls
//! on a `Sink`. Only one set per block is kept.
//!
//! Points: each statement, and each terminator, is one point, numbered
//! block by block (`Cfg::point`). A block with `n` statements has `n + 1`
//! points; index `n` is its terminator.

use alloc::vec;
use alloc::vec::Vec;

use super::bitset::{BitMatrix, BitSet};
use crate::ir::{Body, TermKind, Terminator};

#[inline(always)]
pub fn for_each_succ(t: &Terminator, mut f: impl FnMut(usize)) {
    match &t.kind {
        TermKind::Goto(b) => f(b.0 as usize),
        // Borrowck's CFG has the imaginary edge too.
        TermKind::FalseEdge { real, imaginary } => {
            f(real.0 as usize);
            f(imaginary.0 as usize)
        }
        TermKind::SwitchInt { targets, otherwise, .. } => {
            for (_, b) in targets {
                f(b.0 as usize);
            }
            f(otherwise.0 as usize);
        }
        TermKind::Return | TermKind::Unreachable => {}
        TermKind::Call { target, .. } => {
            if let Some(b) = target {
                f(b.0 as usize)
            }
        }
        TermKind::Assert { target, .. } | TermKind::Drop { target, .. } => f(target.0 as usize),
    }
}

/// Point numbering and predecessor lists (compressed: one allocation).
pub struct Cfg {
    /// The first point of each block, plus the total at the end.
    pub start: Vec<u32>,
    pred_off: Vec<u32>,
    preds: Vec<u32>,
}

impl Cfg {
    pub fn new(body: &Body) -> Cfg {
        let n = body.blocks.len();
        let mut start = Vec::with_capacity(n + 1);
        let mut p = 0u32;
        let mut npred = vec![0u32; n + 1];
        for b in &body.blocks {
            start.push(p);
            p += b.stmts.len() as u32 + 1;
            for_each_succ(&b.term, |s| npred[s + 1] += 1);
        }
        start.push(p);
        for i in 0..n {
            npred[i + 1] += npred[i];
        }
        let mut preds = vec![0u32; npred[n] as usize];
        let mut fill = npred.clone();
        for (i, b) in body.blocks.iter().enumerate() {
            for_each_succ(&b.term, |s| {
                preds[fill[s] as usize] = i as u32;
                fill[s] += 1;
            });
        }
        Cfg { start, pred_off: npred, preds }
    }
    pub fn points(&self) -> usize {
        *self.start.last().unwrap() as usize
    }
    #[inline(always)]
    pub fn point(&self, bb: usize, idx: usize) -> usize {
        self.start[bb] as usize + idx
    }
    /// The block and index of a point.
    pub fn locate(&self, p: usize) -> (usize, usize) {
        let b = match self.start.binary_search(&(p as u32)) {
            Ok(i) => i,
            Err(i) => i - 1,
        };
        (b, p - self.start[b] as usize)
    }
    #[inline(always)]
    pub fn preds(&self, bb: usize) -> &[u32] {
        &self.preds[self.pred_off[bb] as usize..self.pred_off[bb + 1] as usize]
    }
    pub fn bytes(&self) -> usize {
        (self.start.len() + self.pred_off.len() + self.preds.len()) * 4
    }
}

/// Where an analysis puts its effects (a state, or a collector of uses).
pub trait Sink {
    fn gen(&mut self, i: usize);
    fn kill(&mut self, i: usize);
}

impl Sink for BitSet {
    #[inline(always)]
    fn gen(&mut self, i: usize) {
        self.insert(i)
    }
    #[inline(always)]
    fn kill(&mut self, i: usize) {
        self.remove(i)
    }
}

pub trait Analysis {
    const BACKWARD: bool;
    fn domain(&self) -> usize;
    /// The state on entry to block 0 (forward analyses). Backward analyses
    /// start empty at every exit.
    fn boundary(&self, _s: &mut BitSet) {}
    /// Applied before `effect` at each point (forward only); visitors see
    /// the state between the two.
    fn before<S: Sink>(&self, _body: &Body, _bb: usize, _idx: usize, _s: &mut S) {}
    /// The effect of point `idx` of block `bb`.
    fn effect<S: Sink>(&self, body: &Body, bb: usize, idx: usize, s: &mut S);
    /// Whether block `bb` takes an empty state to an empty state (it
    /// only kills), so a visit with an empty state can be skipped.
    fn quiet(&self, _bb: usize) -> bool {
        false
    }
}

/// The fixpoint: for a forward analysis the state on entry to each block,
/// for a backward one the state on exit.
pub struct Results {
    /// Row b: block b's set (one allocation for all blocks).
    pub at: BitMatrix,
}

impl Results {
    pub fn bytes(&self) -> usize {
        self.at.bytes()
    }
}

/// Bytes `iterate` keeps for an analysis over `body`: one set per block.
pub fn flow_bytes(blocks: usize, domain: usize) -> usize {
    blocks * super::bitset::words(domain) * 4
}

/// Apply block `bb`'s effects to `s`, in the analysis's direction.
fn transfer<A: Analysis>(a: &A, body: &Body, bb: usize, s: &mut BitSet) {
    let len = body.blocks[bb].stmts.len();
    if A::BACKWARD {
        for idx in (0..=len).rev() {
            a.effect(body, bb, idx, s);
        }
    } else {
        for idx in 0..=len {
            a.before(body, bb, idx, s);
            a.effect(body, bb, idx, s);
        }
    }
}

/// The fixpoint. Block transfer functions are not stored: a block's
/// effects are re-applied each time it is visited, which costs a little
/// time and saves two sets per block (plan 4.3).
pub fn iterate<A: Analysis>(a: &A, body: &Body, cfg: &Cfg) -> Results {
    let n = body.blocks.len();
    let d = a.domain();
    let mut at = BitMatrix::new(n, d);
    let mut tmp = BitSet::new(d);
    if !A::BACKWARD && n > 0 {
        a.boundary(&mut tmp);
        at.union_row_with(0, tmp.raw());
    }
    let mut queued = BitSet::new(n);
    let mut work: Vec<u32> = Vec::with_capacity(n);
    // Pop order: forward from block 0, backward from the last block.
    for i in 0..n {
        let b = if A::BACKWARD { i } else { n - 1 - i };
        work.push(b as u32);
        queued.insert(b);
    }
    while let Some(b) = work.pop() {
        let b = b as usize;
        queued.remove(b);
        if a.quiet(b) && at.row(b).iter().all(|&w| w == 0) {
            continue; // its successors would gain nothing
        }
        tmp.copy_from_words(at.row(b));
        transfer(a, body, b, &mut tmp);
        if A::BACKWARD {
            for &p in cfg.preds(b) {
                let p = p as usize;
                if at.union_row_with(p, tmp.raw()) && !queued.contains(p) {
                    queued.insert(p);
                    work.push(p as u32);
                }
            }
        } else {
            for_each_succ(&body.blocks[b].term, |s| {
                if at.union_row_with(s, tmp.raw()) && !queued.contains(s) {
                    queued.insert(s);
                    work.push(s as u32);
                }
            });
        }
    }
    Results { at }
}

/// Walk block `bb` of a forward analysis: `f(idx, state)` sees the state
/// after `before` and before `effect` of each point.
pub fn visit_forward<A: Analysis>(
    a: &A,
    body: &Body,
    res: &Results,
    bb: usize,
    s: &mut BitSet,
    mut f: impl FnMut(usize, &BitSet),
) {
    s.copy_from_words(res.at.row(bb));
    for idx in 0..=body.blocks[bb].stmts.len() {
        a.before(body, bb, idx, s);
        f(idx, s);
        a.effect(body, bb, idx, s);
    }
}

/// Walk block `bb` of a backward analysis from its end: `f(idx, state)`
/// sees the state on entry to each point (after its effect).
pub fn visit_backward<A: Analysis>(
    a: &A,
    body: &Body,
    res: &Results,
    bb: usize,
    s: &mut BitSet,
    mut f: impl FnMut(usize, &BitSet),
) {
    s.copy_from_words(res.at.row(bb));
    for idx in (0..=body.blocks[bb].stmts.len()).rev() {
        a.effect(body, bb, idx, s);
        f(idx, s);
    }
}
