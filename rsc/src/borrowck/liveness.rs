//! Backward liveness of locals (plan 5.2 item 3), with rustc's def/use
//! rules: assigning a whole local defines it; assigning through a deref
//! uses the pointer; assigning a field neither defines nor uses.
//!
//! `Drop` is not a use here. A local that is live only for its drop keeps
//! its regions live only if a user `Drop` impl could see them: an ADT with
//! lifetime parameters and an `impl Drop` (M3 allows both) can therefore
//! miss an error at its drop, never add one; the library containers are
//! `#[may_dangle]`. M5/M6 add drop-liveness for `Box<T>` and such ADTs.
//!
//! Loan values need the liveness of only a few locals (those a loan's
//! region reaches), so it is found by walking back from their uses
//! (`Events`, `walk`) rather than by a dataflow over all locals; the
//! dataflow form (`Liveness`) is kept as the reference the tests compare
//! the walk with.

use alloc::vec;
use alloc::vec::Vec;

use super::bitset::BitSet;
use super::dataflow::{Analysis, Cfg, Sink};
use super::moves::rv_operands;
use crate::ir::{Body, Callee, Operand, Place, Proj, Rvalue, StmtKind, TermKind, RETURN_PLACE};

/// Liveness of all locals as a backward dataflow (the tests' reference).
pub struct Liveness {
    pub n: usize,
}

pub const NO: u32 = u32::MAX;

#[inline(always)]
fn use_place<S: Sink>(p: &Place, s: &mut S) {
    s.gen(p.local.0 as usize);
    for e in &p.proj {
        if let Proj::Index(i) = e {
            s.gen(i.0 as usize);
        }
    }
}

#[inline(always)]
fn use_operand<S: Sink>(o: &Operand, s: &mut S) {
    if let Operand::Copy(p) | Operand::Move(p) = o {
        use_place(p, s);
    }
}

/// The destination of an assignment or call.
#[inline(always)]
fn def_place<S: Sink>(p: &Place, s: &mut S) {
    if p.proj.is_empty() {
        s.kill(p.local.0 as usize);
    } else if p.proj.contains(&Proj::Deref) {
        use_place(p, s);
    } else {
        for e in &p.proj {
            if let Proj::Index(i) = e {
                s.gen(i.0 as usize);
            }
        }
    }
}

impl Analysis for Liveness {
    const BACKWARD: bool = true;
    fn domain(&self) -> usize {
        self.n
    }
    fn effect<S: Sink>(&self, body: &Body, bb: usize, idx: usize, s: &mut S) {
        effect(body, bb, idx, s)
    }
}

fn effect<S: Sink>(body: &Body, bb: usize, idx: usize, s: &mut S) {
    {
        let b = &body.blocks[bb];
        if idx < b.stmts.len() {
            match &b.stmts[idx].kind {
                StmtKind::Assign(p, rv) => {
                    def_place(p, s);
                    match rv {
                        Rvalue::Ref(_, q) | Rvalue::Subslice(_, q, _, _) | Rvalue::Len(q) | Rvalue::Discriminant(q) => {
                            use_place(q, s)
                        }
                        _ => {}
                    }
                    rv_operands(rv, |o| use_operand(o, s));
                }
                StmtKind::FakeRead(p) | StmtKind::SetDiscriminant(p, _) => use_place(p, s),
                _ => {}
            }
            return;
        }
        match &b.term.kind {
            TermKind::SwitchInt { discr, .. } => use_operand(discr, s),
            TermKind::Return => s.gen(RETURN_PLACE.0 as usize),
            TermKind::Call { func, args, dest, .. } => {
                def_place(dest, s);
                if let Callee::Ptr(o) = func {
                    use_operand(o, s);
                }
                for o in args {
                    use_operand(o, s);
                }
            }
            TermKind::Assert { cond, .. } => use_operand(cond, s),
            _ => {}
        }
    }
}

/// The def/use events of a few locals, for liveness by walking back from
/// uses instead of a dataflow over the whole body: cheaper when only some
/// locals matter (the ones a loan's region reaches), since the cost is
/// one pass to collect plus the size of the live ranges.
///
/// Slot `k` (`map[l] == k`) has `ev[off[k]..off[k + 1]]`, in point order,
/// `point << 1 | 1` for a point that leaves the local live on entry (a
/// use) and `point << 1` for one that leaves it dead (a definition): the
/// net effect of the point, its last `gen` or `kill`.
#[derive(Default)]
pub struct Events {
    off: Vec<u32>,
    ev: Vec<u32>,
}

impl Events {
    pub fn of(&self, k: usize) -> &[u32] {
        &self.ev[self.off[k] as usize..self.off[k + 1] as usize]
    }
    pub fn bytes(&self) -> usize {
        (self.off.len() + self.ev.capacity()) * 4
    }
}

struct Collect<'a> {
    map: &'a [u32],
    raw: &'a mut Vec<(u32, u32)>,
    point: u32,
}

impl Sink for Collect<'_> {
    #[inline(always)]
    fn gen(&mut self, i: usize) {
        let k = self.map[i];
        if k != NO {
            self.raw.push((k, self.point << 1 | 1));
        }
    }
    #[inline(always)]
    fn kill(&mut self, i: usize) {
        let k = self.map[i];
        if k != NO {
            self.raw.push((k, self.point << 1));
        }
    }
}

/// Collects events point by point, during some other walk of the body
/// (the constraint pass), so the body is read once.
pub struct Collector {
    raw: Vec<(u32, u32)>,
}

impl Collector {
    pub fn new(points: usize) -> Collector {
        Collector { raw: Vec::with_capacity(points) }
    }

    /// The events of point `idx` of block `bb` (point number `point`).
    pub fn point(&mut self, body: &Body, map: &[u32], bb: usize, idx: usize, point: u32) {
        let start = self.raw.len();
        effect(body, bb, idx, &mut Collect { map, raw: &mut self.raw, point });
        // Only the last event of a slot at a point counts.
        let seg = &mut self.raw[start..];
        if seg.len() < 2 {
            return;
        }
        for a in 0..seg.len() {
            if seg[a + 1..].iter().any(|e| e.0 == seg[a].0) {
                seg[a].0 = NO;
            }
        }
    }

    /// Bucket by slot, keeping point order: counts in off[k + 1], starts
    /// by prefix sum, fill with off[k] as the cursor, then shift back.
    pub fn finish(self, n: usize) -> Events {
        let raw = self.raw;
        let mut off = vec![0u32; n + 1];
        for &(k, _) in &raw {
            if k != NO {
                off[k as usize + 1] += 1;
            }
        }
        for k in 0..n {
            off[k + 1] += off[k];
        }
        let mut ev = vec![0u32; off[n] as usize];
        for &(k, e) in &raw {
            if k != NO {
                ev[off[k as usize] as usize] = e;
                off[k as usize] += 1;
            }
        }
        drop(raw);
        for k in (1..=n).rev() {
            off[k] = off[k - 1];
        }
        off[0] = 0;
        Events { off, ev }
    }
}

/// Collect the events of the `n` slots of `map` in a walk of its own.
#[cfg(test)]
pub fn events(body: &Body, cfg: &Cfg, map: &[u32], n: usize) -> Events {
    let mut c = Collector::new(cfg.points());
    for (bb, b) in body.blocks.iter().enumerate() {
        for idx in 0..=b.stmts.len() {
            c.point(body, map, bb, idx, cfg.point(bb, idx) as u32);
        }
    }
    c.finish(n)
}

/// Add to `live` the points where a slot is live on entry, given its
/// events: backward from each use, through predecessors, stopping at
/// definitions. The same sets a backward dataflow finds. A block with no
/// events of the slot is filled at once, a word at a time. `dead` (over
/// points), `busy` (over blocks) and `stack` are scratch, `dead` and
/// `busy` empty on entry and on return.
pub fn walk(
    body: &Body,
    cfg: &Cfg,
    ev: &[u32],
    live: &mut BitSet,
    dead: &mut BitSet,
    busy: &mut BitSet,
    stack: &mut Vec<(u32, u32)>,
) {
    stack.clear();
    for &e in ev {
        let p = (e >> 1) as usize;
        let bb = cfg.locate(p).0;
        busy.insert(bb);
        if e & 1 == 0 {
            dead.insert(p);
        } else if !live.contains(p) {
            live.insert(p);
            stack.push((p as u32, bb as u32));
        }
    }
    while let Some((p, bb)) = stack.pop() {
        let (mut p, bb) = (p as usize, bb as usize);
        let first = cfg.point(bb, 0);
        if !busy.contains(bb) {
            // p is live and nothing above it in the block touches the slot.
            live.insert_range(first, p + 1);
            p = first;
        }
        if p > first {
            let q = p - 1;
            if !live.contains(q) && !dead.contains(q) {
                live.insert(q);
                stack.push((q as u32, bb as u32));
            }
        } else {
            for &pb in cfg.preds(bb) {
                let pb = pb as usize;
                let q = cfg.point(pb, body.blocks[pb].stmts.len());
                if !live.contains(q) && !dead.contains(q) {
                    live.insert(q);
                    stack.push((q as u32, pb as u32));
                }
            }
        }
    }
    for &e in ev {
        let p = (e >> 1) as usize;
        dead.remove(p);
        busy.remove(cfg.locate(p).0);
    }
}
