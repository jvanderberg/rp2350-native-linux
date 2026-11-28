//! Linear-scan register allocation of IR locals (plan 3.3 item 4).
//! Owner: workstream F.
//!
//! The candidates are the locals the lowering can keep in one register:
//! scalars of at most 4 bytes whose address is never taken (a place that
//! projects into the local other than through a `Deref` of its value,
//! or a `Ref`/`Subslice` of it). Each gets one live interval, the convex
//! hull of the positions where it is live (block-level liveness, then
//! each use and definition), and the scan hands out r4-r11, low
//! registers first. When none is free, the interval that ends last is
//! spilled: it stays in its frame slot for the whole function. Locals
//! are never split.
//!
//! Only callee-saved registers are handed out, so every interval may
//! cross a call. The v0 instruction selection uses r0-r3, r12 and lr as
//! scratch inside each statement, so they can't hold a local between
//! statements (that waits for a selector that allocates its own
//! temporaries).

use alloc::vec;
use alloc::vec::Vec;

use crate::codegen::thumb::Reg;
use crate::ir::*;

/// How a statement or terminator touches a local.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ev {
    /// reads its value
    Use,
    /// overwrites all of it
    Def,
    /// takes its address or accesses part of its memory
    Addr,
}

fn place(p: &Place, write: bool, addr: bool, f: &mut dyn FnMut(Local, Ev)) {
    for pr in &p.proj {
        if let Proj::Index(i) = pr {
            f(*i, Ev::Use);
        }
    }
    if p.proj.is_empty() {
        f(p.local, if addr { Ev::Addr } else if write { Ev::Def } else { Ev::Use });
    } else if p.proj[0] == Proj::Deref {
        f(p.local, Ev::Use);
    } else {
        f(p.local, Ev::Addr);
    }
}

fn operand(o: &Operand, f: &mut dyn FnMut(Local, Ev)) {
    if let Operand::Copy(p) | Operand::Move(p) = o {
        place(p, false, false, f);
    }
}

/// The events of one statement, reads before the write.
pub fn stmt_events(s: &Stmt, f: &mut dyn FnMut(Local, Ev)) {
    match &s.kind {
        StmtKind::Assign(p, rv) => {
            match rv {
                Rvalue::Use(o) | Rvalue::Repeat(o, _) | Rvalue::UnOp(_, o) | Rvalue::Cast(_, o, _) => operand(o, f),
                Rvalue::BinOp(_, a, b) | Rvalue::CheckedBinOp(_, a, b) => {
                    operand(a, f);
                    operand(b, f);
                }
                Rvalue::Ref(_, q) => place(q, false, true, f),
                Rvalue::Subslice(_, q, a, b) => {
                    place(q, false, true, f);
                    operand(a, f);
                    operand(b, f);
                }
                Rvalue::Aggregate(_, os) => {
                    for o in os {
                        operand(o, f);
                    }
                }
                Rvalue::Discriminant(q) | Rvalue::Len(q) => place(q, false, false, f),
            }
            place(p, true, false, f);
        }
        StmtKind::SetDiscriminant(p, _) => place(p, true, true, f),
        StmtKind::StorageLive(_) | StmtKind::StorageDead(_) | StmtKind::FakeRead(_) | StmtKind::Nop => {}
    }
}

pub fn term_events(t: &Terminator, f: &mut dyn FnMut(Local, Ev)) {
    match &t.kind {
        TermKind::Goto(_) | TermKind::Unreachable => {}
        TermKind::Return => f(RETURN_PLACE, Ev::Use),
        TermKind::SwitchInt { discr, .. } => operand(discr, f),
        TermKind::Call { func, args, dest, .. } => {
            if let Callee::Ptr(o) = func {
                operand(o, f);
            }
            for a in args {
                operand(a, f);
            }
            place(dest, true, false, f);
        }
        TermKind::Assert { cond, msg, .. } => {
            operand(cond, f);
            if let AssertKind::Bounds { len, index } = msg {
                operand(len, f);
                operand(index, f);
            }
        }
        TermKind::Drop { place: p, .. } => place(p, false, false, f),
    }
}

pub fn successors(t: &Terminator) -> Vec<Bb> {
    match &t.kind {
        TermKind::Goto(b) | TermKind::Drop { target: b, .. } | TermKind::Assert { target: b, .. } => vec![*b],
        TermKind::SwitchInt { targets, otherwise, .. } => {
            let mut v: Vec<Bb> = targets.iter().map(|&(_, b)| b).collect();
            v.push(*otherwise);
            v
        }
        TermKind::Call { target, .. } => target.iter().copied().collect(),
        TermKind::Return | TermKind::Unreachable => Vec::new(),
    }
}

/// Locals whose address is taken, or whose memory is accessed in part.
pub fn addressed(body: &Body) -> Vec<bool> {
    let mut a = vec![false; body.locals.len()];
    let mut f = |l: Local, e: Ev| {
        if e == Ev::Addr {
            a[l.0 as usize] = true;
        }
    };
    for b in &body.blocks {
        for s in &b.stmts {
            stmt_events(s, &mut f);
        }
        term_events(&b.term, &mut f);
    }
    a
}

struct Bits {
    w: usize,
    v: Vec<u64>,
}

impl Bits {
    fn new(blocks: usize, locals: usize) -> Bits {
        let w = (locals + 63) / 64;
        Bits { w, v: vec![0; w * blocks] }
    }
    fn set(&mut self, b: usize, l: usize) {
        self.v[b * self.w + l / 64] |= 1 << (l % 64);
    }
    fn get(&self, b: usize, l: usize) -> bool {
        self.v[b * self.w + l / 64] & (1 << (l % 64)) != 0
    }
}

/// Assign registers from `pool` (in order of preference) to the locals
/// marked in `cand`: the register of each local, or None (its frame slot).
/// `weight` is what keeping a local in a register is worth (its uses):
/// when the registers run out, the lightest interval (of those live and
/// the new one) is spilled, the one that ends last among equals.
/// `width` 2 marks an 8-byte local, which needs two registers (any two:
/// the lowering moves words one by one); it gets them only when two are
/// free, and never evicts another interval. Returns each local's
/// register (the low word's) and, for a pair, the high word's.
pub fn allocate(body: &Body, cand: &[bool], width: &[u8], weight: &[u32], pool: &[Reg]) -> (Vec<Option<Reg>>, Vec<Option<Reg>>) {
    let n = body.locals.len();
    let nb = body.blocks.len();
    let mut regs = vec![None; n];
    let mut his = vec![None; n];
    if !cand.iter().any(|&c| c) || pool.is_empty() {
        return (regs, his);
    }
    // per-block gen (used before defined) and kill (defined)
    let mut gen = Bits::new(nb, n);
    let mut kill = Bits::new(nb, n);
    for (bi, b) in body.blocks.iter().enumerate() {
        let mut f = |l: Local, e: Ev| {
            let l = l.0 as usize;
            if !cand[l] {
                return;
            }
            match e {
                Ev::Use | Ev::Addr => {
                    if !kill.get(bi, l) {
                        gen.set(bi, l)
                    }
                }
                Ev::Def => kill.set(bi, l),
            }
        };
        for s in &b.stmts {
            stmt_events(s, &mut f);
        }
        term_events(&b.term, &mut f);
    }
    let succ: Vec<Vec<Bb>> = body.blocks.iter().map(|b| successors(&b.term)).collect();
    // live_in = gen | (live_out & !kill), to a fixed point (backward)
    let w = gen.w;
    let mut live_in = vec![0u64; w * nb];
    let mut live_out = vec![0u64; w * nb];
    loop {
        let mut changed = false;
        for bi in (0..nb).rev() {
            for k in 0..w {
                let mut out = 0;
                for s in &succ[bi] {
                    if let Some(v) = live_in.get(s.0 as usize * w + k) {
                        out |= *v;
                    }
                }
                let inn = gen.v[bi * w + k] | (out & !kill.v[bi * w + k]);
                if out != live_out[bi * w + k] || inn != live_in[bi * w + k] {
                    changed = true;
                    live_out[bi * w + k] = out;
                    live_in[bi * w + k] = inn;
                }
            }
        }
        if !changed {
            break;
        }
    }
    // intervals over positions: each statement and terminator, in order
    let mut lo = vec![u32::MAX; n];
    let mut hi = vec![0u32; n];
    let rec = |l: usize, p: u32, lo: &mut Vec<u32>, hi: &mut Vec<u32>| {
        lo[l] = lo[l].min(p);
        hi[l] = hi[l].max(p);
    };
    for l in 0..=body.arg_count as usize {
        if l < n && cand[l] {
            rec(l, 0, &mut lo, &mut hi);
        }
    }
    let mut pos = 1u32;
    for (bi, b) in body.blocks.iter().enumerate() {
        let start = pos;
        let end = start + b.stmts.len() as u32;
        for l in 0..n {
            if !cand[l] {
                continue;
            }
            let bit = 1u64 << (l % 64);
            if live_in[bi * w + l / 64] & bit != 0 {
                rec(l, start, &mut lo, &mut hi);
            }
            if live_out[bi * w + l / 64] & bit != 0 {
                rec(l, end, &mut lo, &mut hi);
            }
        }
        for s in &b.stmts {
            let mut f = |l: Local, _: Ev| {
                if cand[l.0 as usize] {
                    rec(l.0 as usize, pos, &mut lo, &mut hi)
                }
            };
            stmt_events(s, &mut f);
            pos += 1;
        }
        let mut f = |l: Local, _: Ev| {
            if cand[l.0 as usize] {
                rec(l.0 as usize, pos, &mut lo, &mut hi)
            }
        };
        term_events(&b.term, &mut f);
        pos += 1;
    }
    // the scan
    let mut order: Vec<usize> = (0..n).filter(|&l| cand[l] && lo[l] != u32::MAX).collect();
    order.sort_by_key(|&l| (lo[l], l));
    let mut free: Vec<usize> = (0..pool.len()).collect(); // pool indexes, sorted
    // (local, pool index, the high word's pool index for a pair)
    let mut active: Vec<(usize, usize, Option<usize>)> = Vec::new();
    fn give(free: &mut Vec<usize>, r: usize) {
        let at = free.partition_point(|&x| x < r);
        free.insert(at, r);
    }
    for l in order {
        active.retain(|&(a, r, h)| {
            if hi[a] < lo[l] {
                give(&mut free, r);
                if let Some(h) = h {
                    give(&mut free, h);
                }
                false
            } else {
                true
            }
        });
        if width[l] == 2 {
            if free.len() >= 2 {
                let (r, h) = (free.remove(0), free.remove(0));
                regs[l] = Some(pool[r]);
                his[l] = Some(pool[h]);
                active.push((l, r, Some(h)));
            }
            continue;
        }
        if !free.is_empty() {
            let r = free.remove(0);
            regs[l] = Some(pool[r]);
            active.push((l, r, None));
            continue;
        }
        // spill the lightest (the one that ends last among equals)
        let key = |x: usize| (core::cmp::Reverse(weight[x]), hi[x], x);
        let (k, &(a, r, h)) = active.iter().enumerate().max_by_key(|(_, &(a, _, _))| key(a)).unwrap();
        if key(a) > key(l) {
            regs[a] = None;
            his[a] = None;
            if let Some(h) = h {
                give(&mut free, h);
            }
            regs[l] = Some(pool[r]);
            active[k] = (l, r, None);
        }
    }
    (regs, his)
}
