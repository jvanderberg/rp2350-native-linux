//! The LIR: Thumb-2 instructions over virtual registers (plan 3.3
//! items 2-4), its register allocator and its encoding.
//!
//! [`super::isel`] selects instructions for one body into a [`Func`]:
//! every value is a 32-bit virtual register ([`V`] 16 and up), and the
//! physical registers appear only where the calling convention puts a
//! value (arguments and results in r0-r3, the clobbers of a call).
//! Frame memory is named by [`Base`]: a slot, an incoming or outgoing
//! stack argument word, resolved once the frame is laid out.
//!
//! [`allocate`] is linear scan over live intervals with holes (Wimmer and
//! Mössenböck, without interval splitting): block liveness by backward
//! dataflow, then the ranges of each register; r0-r3 and r12 go to
//! intervals that no call clobbers, r4-r11 to the rest. When the
//! registers run out, the cheapest intervals (uses weighted by loop
//! depth, per position held) are spilled: each use loads into a new short-lived register
//! and each definition stores one, and the allocation runs again.
//!
//! [`emit`] lays out the frame (the callee-saved registers used, lr
//! when there is a call, spill and memory slots, outgoing arguments: a
//! leaf that needs none of them has no frame at all) and encodes.
//! Instructions that leave the flags alone are encoded so whenever the
//! flags are live across them.

use alloc::vec;
use alloc::vec::Vec;

use super::{err, Cx, R};
use crate::codegen::thumb::asm::{Asm, Code, Label};
use crate::codegen::thumb::enc::{self, Addr, Dp, Ext, Mem, Mull, Test};
use crate::codegen::thumb::frame::Frame;
use crate::codegen::thumb::{Cond, Flags, Op2, Reg, Shift, ShiftKind};
use crate::codegen::Sym;
use crate::diag::FileId;

/// A register: 0-15 the physical ones, 16 and up virtual.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct V(pub u32);

pub const NPHYS: u32 = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lab(pub u32);

/// The base of a memory operand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Base {
    R(V),
    /// a frame slot
    Slot(u32),
    /// incoming stack argument word k
    In(u32),
    /// the outgoing stack argument area (sp)
    Out,
}

/// A flexible second operand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum B2 {
    R(V),
    Imm(u32),
    Sh(V, Shift),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum To {
    Sym(Sym),
    /// a runtime, libgcc or libc function, declared when emitted
    Ext(&'static str),
    R(V),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddrK {
    Sym(Sym, i32),
    /// an `rs_loc` record of this body's file: (line, col)
    Loc(u32, u32),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum I {
    /// rd = rn op b; `s`: the flags are wanted
    Dp { op: Dp, s: bool, rd: V, rn: V, b: B2 },
    Mvn { rd: V, rm: V },
    Test { op: Test, rn: V, b: B2 },
    /// n in 1..=32 (lsl: 1..=31)
    Shift { k: ShiftKind, s: bool, rd: V, rm: V, n: u8 },
    ShiftReg { k: ShiftKind, s: bool, rd: V, rn: V, rm: V },
    Imm { rd: V, v: u32 },
    Addr { rd: V, a: AddrK },
    /// rd = the address base + off
    Lea { rd: V, base: Base, off: i32 },
    Mul { rd: V, rn: V, rm: V },
    Mla { rd: V, rn: V, rm: V, ra: V },
    Mls { rd: V, rn: V, rm: V, ra: V },
    Mull { op: Mull, lo: V, hi: V, rn: V, rm: V },
    Div { s: bool, rd: V, rn: V, rm: V },
    Ext { op: Ext, rd: V, rm: V },
    /// off: what enc::off_ok accepts when the base is a register
    Ld { m: Mem, rt: V, base: Base, off: i32 },
    St { m: Mem, rt: V, base: Base, off: i32 },
    /// rd = cond ? 1 : 0 (it, mov, mov)
    SetCond { rd: V, c: Cond },
    Copy { rd: V, rs: V },
    /// uses the argument registers in `uses` (bit k: rk); clobbers
    /// r0-r3, r12, lr (unless it never returns)
    Call { to: To, uses: u8, noret: bool },
    Bind(Lab),
    B(Lab),
    Bc(Cond, Lab),
    Cbz { nz: bool, rn: V, l: Lab },
    /// tbb/tbh on rn, already bounds-checked
    Table { rn: V, ls: Vec<Lab> },
    /// the epilogue; uses r0..n
    Ret { n: u8 },
    Udf,
    /// cmp a0, b0; it eq; cmpeq a1, b1
    Cmp64Eq { a0: V, a1: V, b0: V, b1: V },
}

const CLOBBERS: [u32; 6] = [0, 1, 2, 3, 12, 14];

impl I {
    /// Visit the registers: (reg, is a definition). Uses come first.
    pub fn visit(&mut self, f: &mut dyn FnMut(&mut V, bool)) {
        fn b2(b: &mut B2, f: &mut dyn FnMut(&mut V, bool)) {
            if let B2::R(v) | B2::Sh(v, _) = b {
                f(v, false)
            }
        }
        fn base(b: &mut Base, f: &mut dyn FnMut(&mut V, bool)) {
            if let Base::R(v) = b {
                f(v, false)
            }
        }
        match self {
            I::Dp { rd, rn, b, .. } => {
                f(rn, false);
                b2(b, f);
                f(rd, true);
            }
            I::Mvn { rd, rm } | I::Shift { rd, rm, .. } | I::Ext { rd, rm, .. } => {
                f(rm, false);
                f(rd, true);
            }
            I::Test { rn, b, .. } => {
                f(rn, false);
                b2(b, f);
            }
            I::ShiftReg { rd, rn, rm, .. } | I::Mul { rd, rn, rm } | I::Div { rd, rn, rm, .. } => {
                f(rn, false);
                f(rm, false);
                f(rd, true);
            }
            I::Imm { rd, .. } | I::Addr { rd, .. } | I::SetCond { rd, .. } => f(rd, true),
            I::Lea { rd, base: b, .. } => {
                base(b, f);
                f(rd, true);
            }
            I::Mla { rd, rn, rm, ra } | I::Mls { rd, rn, rm, ra } => {
                f(rn, false);
                f(rm, false);
                f(ra, false);
                f(rd, true);
            }
            I::Mull { lo, hi, rn, rm, .. } => {
                f(rn, false);
                f(rm, false);
                f(lo, true);
                f(hi, true);
            }
            I::Ld { rt, base: b, .. } => {
                base(b, f);
                f(rt, true);
            }
            I::St { rt, base: b, .. } => {
                f(rt, false);
                base(b, f);
            }
            I::Copy { rd, rs } => {
                f(rs, false);
                f(rd, true);
            }
            I::Call { to, uses, noret } => {
                if let To::R(v) = to {
                    f(v, false);
                }
                for k in 0..4 {
                    if *uses & (1 << k) != 0 {
                        f(&mut V(k), false);
                    }
                }
                if !*noret {
                    for r in CLOBBERS {
                        f(&mut V(r), true);
                    }
                }
            }
            I::Cbz { rn, .. } | I::Table { rn, .. } => f(rn, false),
            I::Ret { n } => {
                for k in 0..*n as u32 {
                    f(&mut V(k), false);
                }
            }
            I::Cmp64Eq { a0, a1, b0, b1 } => {
                f(a0, false);
                f(b0, false);
                f(a1, false);
                f(b1, false);
            }
            I::Bind(_) | I::B(_) | I::Bc(..) | I::Udf => {}
        }
    }

    fn regs(&self, f: &mut dyn FnMut(V, bool)) {
        // a copy to visit (no allocation but for a table's)
        if let I::Table { rn, .. } = self {
            return f(*rn, false);
        }
        self.clone().visit(&mut |v, d| f(*v, d));
    }

    fn reads_flags(&self) -> bool {
        matches!(self, I::Bc(..) | I::SetCond { .. } | I::Dp { op: Dp::Adc | Dp::Sbc, .. })
    }

    /// Sets all the flags the code generator reads.
    fn sets_flags(&self) -> bool {
        matches!(
            self,
            I::Test { .. } | I::Dp { s: true, .. } | I::Shift { s: true, .. } | I::ShiftReg { s: true, .. } | I::Cmp64Eq { .. }
        )
    }

    /// Ends a basic block.
    fn ends(&self) -> bool {
        matches!(self, I::B(_) | I::Bc(..) | I::Cbz { .. } | I::Table { .. } | I::Ret { .. } | I::Udf | I::Call { noret: true, .. })
    }

    /// Control can continue with the next instruction.
    fn falls(&self) -> bool {
        !matches!(self, I::B(_) | I::Table { .. } | I::Ret { .. } | I::Udf | I::Call { noret: true, .. })
    }

    fn targets(&self, f: &mut dyn FnMut(Lab)) {
        match self {
            I::B(l) | I::Bc(_, l) | I::Cbz { l, .. } => f(*l),
            I::Table { ls, .. } => ls.iter().for_each(|&l| f(l)),
            _ => {}
        }
    }
}

/// One function in LIR.
pub struct Func {
    pub code: Vec<I>,
    /// virtual registers handed out: V(16)..V(nv)
    pub nv: u32,
    pub nlab: u32,
    /// frame slots: (size, align)
    pub slots: Vec<(u32, u32)>,
    /// bytes of outgoing stack arguments
    pub out: u32,
    pub file: FileId,
    /// virtual registers that must not be spilled (spill code's own)
    pub tiny: Vec<bool>,
}

impl Func {
    pub fn new(file: FileId) -> Func {
        Func { code: Vec::new(), nv: NPHYS, nlab: 0, slots: Vec::new(), out: 0, file, tiny: Vec::new() }
    }
    pub fn v(&mut self) -> V {
        self.nv += 1;
        V(self.nv - 1)
    }
    pub fn lab(&mut self) -> Lab {
        self.nlab += 1;
        Lab(self.nlab - 1)
    }
    pub fn slot(&mut self, size: u32, align: u32) -> u32 {
        self.slots.push((size, align));
        self.slots.len() as u32 - 1
    }
    pub fn push(&mut self, i: I) {
        self.code.push(i);
    }
}

// ----------------------------------------------------------------------
// liveness

/// Basic blocks as instruction ranges [from, to), and their successors.
struct Cfg {
    blocks: Vec<(usize, usize)>,
    succ: Vec<Vec<usize>>,
}

fn cfg(code: &[I], nlab: u32) -> Cfg {
    let mut blocks = Vec::new();
    let mut start = 0;
    for (i, ins) in code.iter().enumerate() {
        if let I::Bind(_) = ins {
            if i > start {
                blocks.push((start, i));
                start = i;
            }
        }
        if ins.ends() {
            blocks.push((start, i + 1));
            start = i + 1;
        }
    }
    if start < code.len() {
        blocks.push((start, code.len()));
    }
    let mut lab_block = vec![usize::MAX; nlab as usize];
    for (bi, &(f, _)) in blocks.iter().enumerate() {
        if let I::Bind(l) = code[f] {
            lab_block[l.0 as usize] = bi;
        }
    }
    let succ = blocks
        .iter()
        .enumerate()
        .map(|(bi, &(_, t))| {
            let mut s = Vec::new();
            let last = &code[t - 1];
            last.targets(&mut |l| {
                let b = lab_block[l.0 as usize];
                if b != usize::MAX && !s.contains(&b) {
                    s.push(b);
                }
            });
            if last.falls() && bi + 1 < blocks.len() && !s.contains(&(bi + 1)) {
                s.push(bi + 1);
            }
            s
        })
        .collect();
    Cfg { blocks, succ }
}

struct Bits {
    w: usize,
    v: Vec<u64>,
}

impl Bits {
    fn new(rows: usize, n: usize) -> Bits {
        let w = (n + 63) / 64;
        Bits { w, v: vec![0; w * rows] }
    }
    fn set(&mut self, r: usize, i: usize) {
        self.v[r * self.w + i / 64] |= 1 << (i % 64);
    }
    fn get(&self, r: usize, i: usize) -> bool {
        self.v[r * self.w + i / 64] & (1 << (i % 64)) != 0
    }
}

/// Live ranges, inclusive, ascending. Position 2i is where instruction
/// i reads, 2i+1 where it writes.
#[derive(Clone, Debug, Default)]
struct Ranges(Vec<(u32, u32)>);

impl Ranges {
    fn start(&self) -> u32 {
        self.0.first().map_or(u32::MAX, |r| r.0)
    }
    fn end(&self) -> u32 {
        self.0.last().map_or(0, |r| r.1)
    }
    fn covers(&self, p: u32) -> bool {
        let i = self.0.partition_point(|r| r.1 < p);
        i < self.0.len() && self.0[i].0 <= p
    }
    /// The first position both cover.
    fn meet(&self, o: &Ranges) -> Option<u32> {
        let (mut i, mut j) = (0, 0);
        while i < self.0.len() && j < o.0.len() {
            let (a, b) = (self.0[i], o.0[j]);
            if a.1 < b.0 {
                i += 1;
            } else if b.1 < a.0 {
                j += 1;
            } else {
                return Some(a.0.max(b.0));
            }
        }
        None
    }
}

/// Ranges of every register (physical ones included) from block
/// liveness. Built backward, so each register's ranges come in
/// descending order and are reversed at the end.
fn ranges(code: &[I], nv: u32, g: &Cfg) -> Vec<Ranges> {
    let n = nv as usize;
    let nb = g.blocks.len();
    let mut gen = Bits::new(nb, n);
    let mut kill = Bits::new(nb, n);
    for (bi, &(f, t)) in g.blocks.iter().enumerate() {
        for ins in &code[f..t] {
            ins.regs(&mut |v, def| {
                let v = v.0 as usize;
                if def {
                    kill.set(bi, v);
                } else if !kill.get(bi, v) {
                    gen.set(bi, v);
                }
            });
        }
    }
    let w = gen.w;
    let mut live_in = vec![0u64; w * nb];
    let mut live_out = vec![0u64; w * nb];
    loop {
        let mut changed = false;
        for bi in (0..nb).rev() {
            for k in 0..w {
                let mut out = 0;
                for &s in &g.succ[bi] {
                    out |= live_in[s * w + k];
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
    let mut rs: Vec<Ranges> = vec![Ranges::default(); n];
    fn add(r: &mut Ranges, from: u32, to: u32) {
        if let Some(last) = r.0.last_mut() {
            if last.0 <= to + 1 {
                last.0 = last.0.min(from);
                last.1 = last.1.max(to);
                return;
            }
        }
        r.0.push((from, to));
    }
    for bi in (0..nb).rev() {
        let (f, t) = g.blocks[bi];
        let (bf, bt) = (2 * f as u32, 2 * t as u32 - 1);
        for k in 0..w {
            let mut m = live_out[bi * w + k];
            while m != 0 {
                let b = m.trailing_zeros() as usize;
                m &= m - 1;
                add(&mut rs[k * 64 + b], bf, bt);
            }
        }
        for i in (f..t).rev() {
            let p = 2 * i as u32;
            let ins = &code[i];
            // definitions, then uses
            ins.regs(&mut |v, def| {
                if def {
                    let r = &mut rs[v.0 as usize];
                    match r.0.last_mut() {
                        Some(last) if last.0 <= p + 1 && p + 1 <= last.1 => last.0 = p + 1,
                        _ => r.0.push((p + 1, p + 1)),
                    }
                }
            });
            ins.regs(&mut |v, def| {
                if !def {
                    add(&mut rs[v.0 as usize], bf, p);
                }
            });
        }
    }
    for r in &mut rs {
        r.0.reverse();
    }
    rs
}

/// Loop depth of each instruction, approximated from back edges in the
/// linear order (a branch to an earlier label).
fn depths(code: &[I], nlab: u32) -> Vec<u32> {
    let mut at = vec![usize::MAX; nlab as usize];
    for (i, ins) in code.iter().enumerate() {
        if let I::Bind(l) = ins {
            at[l.0 as usize] = i;
        }
    }
    let mut d = vec![0i32; code.len() + 1];
    for (i, ins) in code.iter().enumerate() {
        ins.targets(&mut |l| {
            let t = at[l.0 as usize];
            if t != usize::MAX && t <= i {
                d[t] += 1;
                d[i + 1] -= 1;
            }
        });
    }
    let mut out = Vec::with_capacity(code.len());
    let mut c = 0;
    for x in d.iter().take(code.len()) {
        c += x;
        out.push(c.max(0) as u32);
    }
    out
}

// ----------------------------------------------------------------------
// allocation

/// The allocatable registers, in order of preference.
pub const POOL: [Reg; 13] = [
    Reg::R0,
    Reg::R1,
    Reg::R2,
    Reg::R3,
    Reg::R4,
    Reg::R5,
    Reg::R6,
    Reg::R7,
    Reg::R12,
    Reg::R8,
    Reg::R9,
    Reg::R10,
    Reg::R11,
];

/// Assign a physical register to every virtual one, spilling (and
/// rewriting `f`) as needed. `reserve_r12`: keep r12 for the encoder
/// (frames over 4 KiB). The register of each V, indexed by V.0.
pub fn allocate(f: &mut Func, reserve_r12: bool) -> R<Vec<Option<Reg>>> {
    let mut slot_of: Vec<Option<u32>> = Vec::new();
    for _round in 0..32 {
        let g = cfg(&f.code, f.nlab);
        let rs = ranges(&f.code, f.nv, &g);
        let dep = depths(&f.code, f.nlab);
        let n = f.nv as usize;
        f.tiny.resize(n, false);
        // weights and copy partners
        let mut weight = vec![0u64; n];
        let mut partner: Vec<Option<V>> = vec![None; n];
        for (i, ins) in f.code.iter().enumerate() {
            let w = 1u64 << (3 * dep[i].min(5));
            ins.regs(&mut |v, _| weight[v.0 as usize] += w);
            if let I::Copy { rd, rs } = *ins {
                if rd.0 >= NPHYS && (partner[rd.0 as usize].is_none() || rs.0 < NPHYS) {
                    partner[rd.0 as usize] = Some(rs);
                }
                if rs.0 >= NPHYS && (partner[rs.0 as usize].is_none() || rd.0 < NPHYS) {
                    partner[rs.0 as usize] = Some(rd);
                }
            }
        }
        // what keeping each interval in a register is worth: its uses
        // (by loop depth) per position it holds the register; spilling a
        // short one frees nothing, so the long and sparse go first
        for v in NPHYS as usize..n {
            weight[v] = if f.tiny[v] || rs[v].0.is_empty() {
                u64::MAX
            } else {
                let len: u64 = rs[v].0.iter().map(|r| (r.1 - r.0 + 1) as u64).sum();
                weight[v].saturating_mul(256) / len.max(1)
            };
        }
        let pool: Vec<Reg> = POOL.iter().copied().filter(|&r| !(reserve_r12 && r == Reg::R12)).collect();
        let mut reg: Vec<Option<Reg>> = vec![None; n];
        for p in 0..NPHYS as usize {
            reg[p] = Some(Reg(p as u8));
        }
        let mut order: Vec<usize> = (NPHYS as usize..n).filter(|&v| !rs[v].0.is_empty()).collect();
        order.sort_by_key(|&v| (rs[v].start(), v));
        let mut active: Vec<usize> = Vec::new();
        let mut inactive: Vec<usize> = Vec::new();
        let mut spilled: Vec<usize> = Vec::new();
        for &cur in &order {
            let pos = rs[cur].start();
            let mut k = 0;
            while k < active.len() {
                let a = active[k];
                if rs[a].end() < pos {
                    active.swap_remove(k);
                } else if !rs[a].covers(pos) {
                    inactive.push(active.swap_remove(k));
                } else {
                    k += 1;
                }
            }
            let mut k = 0;
            while k < inactive.len() {
                let a = inactive[k];
                if rs[a].end() < pos {
                    inactive.swap_remove(k);
                } else if rs[a].covers(pos) {
                    active.push(inactive.swap_remove(k));
                } else {
                    k += 1;
                }
            }
            // a register is usable when nothing it holds meets cur
            let blocked = |r: Reg, active: &[usize], inactive: &[usize], reg: &[Option<Reg>]| -> bool {
                if rs[r.0 as usize].meet(&rs[cur]).is_some() {
                    return true;
                }
                active.iter().any(|&a| reg[a] == Some(r)) || inactive.iter().any(|&a| reg[a] == Some(r) && rs[a].meet(&rs[cur]).is_some())
            };
            let hint = match partner[cur] {
                Some(p) if p.0 < NPHYS => Some(Reg(p.0 as u8)),
                Some(p) => reg[p.0 as usize],
                None => None,
            };
            let mut pick = None;
            if let Some(h) = hint {
                if pool.contains(&h) && !blocked(h, &active, &inactive, &reg) {
                    pick = Some(h);
                }
            }
            if pick.is_none() {
                pick = pool.iter().copied().find(|&r| !blocked(r, &active, &inactive, &reg));
            }
            if let Some(r) = pick {
                reg[cur] = Some(r);
                active.push(cur);
                continue;
            }
            // spill: the register whose occupants (meeting cur) weigh least
            let mut best: Option<(u64, Reg)> = None;
            for &r in &pool {
                if rs[r.0 as usize].meet(&rs[cur]).is_some() {
                    continue;
                }
                let mut cost = 0u64;
                for &a in active.iter().chain(inactive.iter()) {
                    if reg[a] == Some(r) && rs[a].meet(&rs[cur]).is_some() {
                        cost = cost.saturating_add(weight[a]);
                    }
                }
                if best.map_or(true, |(c, _)| cost < c) {
                    best = Some((cost, r));
                }
            }
            match best {
                Some((cost, r)) if cost < weight[cur] => {
                    let mut k = 0;
                    while k < active.len() {
                        let a = active[k];
                        if reg[a] == Some(r) && rs[a].meet(&rs[cur]).is_some() {
                            reg[a] = None;
                            spilled.push(a);
                            active.swap_remove(k);
                        } else {
                            k += 1;
                        }
                    }
                    let mut k = 0;
                    while k < inactive.len() {
                        let a = inactive[k];
                        if reg[a] == Some(r) && rs[a].meet(&rs[cur]).is_some() {
                            reg[a] = None;
                            spilled.push(a);
                            inactive.swap_remove(k);
                        } else {
                            k += 1;
                        }
                    }
                    reg[cur] = Some(r);
                    active.push(cur);
                }
                _ => {
                    if f.tiny[cur] {
                        return Err(err("lir: out of registers for spill code"));
                    }
                    spilled.push(cur);
                }
            }
        }
        if spilled.is_empty() {
            return Ok(reg);
        }
        slot_of.resize(n, None);
        for &v in &spilled {
            if slot_of[v].is_none() {
                slot_of[v] = Some(f.slot(4, 4));
            }
        }
        spill_rewrite(f, &spilled, &slot_of);
    }
    Err(err("lir: the allocation does not converge"))
}

fn spill_rewrite(f: &mut Func, spilled: &[usize], slot_of: &[Option<u32>]) {
    let mut is = vec![false; f.nv as usize];
    for &v in spilled {
        is[v] = true;
    }
    let code = core::mem::take(&mut f.code);
    let mut out = Vec::with_capacity(code.len() + 2 * spilled.len());
    for mut ins in code {
        // copies to and from a spilled register become the load or store
        if let I::Copy { rd, rs } = ins {
            if is[rd.0 as usize] && !is[rs.0 as usize] {
                out.push(I::St { m: Mem::W, rt: rs, base: Base::Slot(slot_of[rd.0 as usize].unwrap()), off: 0 });
                continue;
            }
            if is[rs.0 as usize] && !is[rd.0 as usize] {
                out.push(I::Ld { m: Mem::W, rt: rd, base: Base::Slot(slot_of[rs.0 as usize].unwrap()), off: 0 });
                continue;
            }
        }
        let mut map: Vec<(V, V, bool, bool)> = Vec::new(); // (old, new, used, defined)
        let fresh = |f: &mut Func| {
            let t = f.v();
            f.tiny.resize(f.nv as usize, false);
            f.tiny[t.0 as usize] = true;
            t
        };
        ins.visit(&mut |v, def| {
            if !is[v.0 as usize] {
                return;
            }
            let old = *v;
            let k = match map.iter().position(|m| m.0 == old) {
                Some(k) => k,
                None => {
                    map.push((old, V(0), false, false));
                    map.len() - 1
                }
            };
            if def {
                map[k].3 = true;
            } else {
                map[k].2 = true;
            }
        });
        for m in &mut map {
            m.1 = fresh(f);
        }
        if !map.is_empty() {
            ins.visit(&mut |v, _| {
                if let Some(m) = map.iter().find(|m| m.0 == *v) {
                    *v = m.1;
                }
            });
        }
        for m in &map {
            if m.2 {
                out.push(I::Ld { m: Mem::W, rt: m.1, base: Base::Slot(slot_of[m.0 .0 as usize].unwrap()), off: 0 });
            }
        }
        out.push(ins);
        for m in &map {
            if m.3 {
                out.push(I::St { m: Mem::W, rt: m.1, base: Base::Slot(slot_of[m.0 .0 as usize].unwrap()), off: 0 });
            }
        }
    }
    f.code = out;
}

// ----------------------------------------------------------------------
// encoding

/// Lay out the frame and encode `f` with the registers from [`allocate`].
pub fn emit(cx: &mut Cx, f: &Func, reg: &[Option<Reg>], reserve_r12: bool) -> R<Code> {
    let r = |v: V| -> R<Reg> { reg.get(v.0 as usize).copied().flatten().ok_or_else(|| err("lir: a register without an allocation")) };
    let mut saved = 0u16;
    for x in reg.iter().skip(NPHYS as usize).flatten() {
        if (4..=11).contains(&x.0) {
            saved |= x.bit();
        }
    }
    let calls = f.code.iter().any(|i| matches!(i, I::Call { .. }));
    // slots above the outgoing arguments, the small (spill) ones first
    let mut order: Vec<usize> = (0..f.slots.len()).collect();
    order.sort_by_key(|&i| (f.slots[i].0 > 4, i));
    let mut off = f.out;
    let mut slot_off = vec![0u32; f.slots.len()];
    for i in order {
        let (size, align) = f.slots[i];
        let al = align.max(4);
        off = (off + al - 1) & !(al - 1);
        slot_off[i] = off;
        off += (size + 3) & !3;
    }
    // 8-byte alignment with nothing else below the pushed registers:
    // one more pushed register is cheaper than sub/add sp
    if off == 0 && (saved != 0 || calls) && (saved.count_ones() + 1) % 2 == 1 {
        if let Some(r) = [Reg::R4, Reg::R5, Reg::R6, Reg::R7].iter().find(|r| saved & r.bit() == 0) {
            saved |= r.bit();
        }
    }
    let frame = Frame::new(saved, off - f.out, f.out, calls);
    if !reserve_r12 && frame.size + 4 * frame.pushed.count_ones() > 4000 {
        return Err(err("lir: a frame too large without a reserved r12"));
    }
    let base = |b: Base| -> R<(Reg, i32)> {
        Ok(match b {
            Base::R(v) => (r(v)?, 0),
            Base::Slot(s) => (Reg::SP, *slot_off.get(s as usize).ok_or_else(|| err("lir: slot out of range"))? as i32),
            Base::In(k) => (Reg::SP, frame.incoming(k) as i32),
            Base::Out => (Reg::SP, 0),
        })
    };
    // flags live after each instruction (they never flow into a label)
    let mut flive = vec![false; f.code.len()];
    let mut live = false;
    for i in (0..f.code.len()).rev() {
        let ins = &f.code[i];
        if !ins.falls() {
            live = false;
        }
        flive[i] = live;
        if ins.sets_flags() {
            live = false;
        }
        if matches!(ins, I::Call { .. } | I::Bind(_)) {
            live = false;
        }
        if ins.reads_flags() {
            live = true;
        }
    }
    let mut a = Asm::new();
    let labels: Vec<Label> = (0..f.nlab).map(|_| a.label()).collect();
    frame.prologue(&mut a);
    for (i, ins) in f.code.iter().enumerate() {
        let fl = if flive[i] { Flags::Keep } else { Flags::Any };
        let sf = |s: bool| if s { Flags::Set } else { fl };
        let b2 = |b: B2| -> R<Op2> {
            Ok(match b {
                B2::R(v) => Op2::r(r(v)?),
                B2::Imm(x) => Op2::Imm(x),
                B2::Sh(v, s) => Op2::Reg(r(v)?, s),
            })
        };
        let ok = match *ins {
            I::Dp { op, s, rd, rn, b } => a.dp(op, sf(s), r(rd)?, r(rn)?, b2(b)?),
            I::Mvn { rd, rm } => a.mvn(fl, r(rd)?, Op2::r(r(rm)?)),
            I::Test { op, rn, b } => a.test(op, r(rn)?, b2(b)?),
            I::Shift { k, s, rd, rm, n } => a.shift(k, sf(s), r(rd)?, r(rm)?, n),
            I::ShiftReg { k, s, rd, rn, rm } => {
                a.shift_reg(k, sf(s), r(rd)?, r(rn)?, r(rm)?);
                true
            }
            I::Imm { rd, v } => {
                a.mov32(fl, r(rd)?, v);
                true
            }
            I::Addr { rd, a: k } => {
                let (s, add) = match k {
                    AddrK::Sym(s, add) => (s, add),
                    AddrK::Loc(line, col) => (cx.loc(f.file, line, col), 0),
                };
                a.mov_addr(r(rd)?, s, add)
            }
            I::Lea { rd, base: b, off } => {
                let (rb, o) = base(b)?;
                let rd = r(rd)?;
                lea(&mut a, fl, rd, rb, o + off)?;
                true
            }
            I::Mul { rd, rn, rm } => a.mul(fl, r(rd)?, r(rn)?, r(rm)?),
            I::Mla { rd, rn, rm, ra } => {
                a.mla(r(rd)?, r(rn)?, r(rm)?, r(ra)?);
                true
            }
            I::Mls { rd, rn, rm, ra } => {
                a.mls(r(rd)?, r(rn)?, r(rm)?, r(ra)?);
                true
            }
            I::Mull { op, lo, hi, rn, rm } => {
                a.mull(op, r(lo)?, r(hi)?, r(rn)?, r(rm)?);
                true
            }
            I::Div { s, rd, rn, rm } => {
                a.div(s, r(rd)?, r(rn)?, r(rm)?);
                true
            }
            I::Ext { op, rd, rm } => a.ext(op, r(rd)?, r(rm)?, 0),
            I::Ld { m, rt, base: b, off } | I::St { m, rt, base: b, off } => {
                let load = matches!(ins, I::Ld { .. });
                let (rb, o) = base(b)?;
                let rt = r(rt)?;
                let o = o + off;
                if enc::off_ok(o) {
                    if load {
                        a.ldr(m, rt, Addr::Off(rb, o))
                    } else {
                        a.str(m, rt, Addr::Off(rb, o))
                    }
                } else {
                    // the address in rt (a load) or r12 (a store)
                    let t = if load { rt } else { Reg::R12 };
                    if !load && !reserve_r12 {
                        return Err(err("lir: a far store without a reserved r12"));
                    }
                    lea(&mut a, Flags::Keep, t, rb, o & !0xfff)?;
                    if load {
                        a.ldr(m, rt, Addr::Off(t, o & 0xfff))
                    } else {
                        a.str(m, rt, Addr::Off(t, o & 0xfff))
                    }
                }
            }
            I::SetCond { rd, c } => {
                let rd = r(rd)?;
                a.it(c, &[false]);
                a.mov(Flags::Any, rd, Op2::Imm(1));
                a.mov(Flags::Any, rd, Op2::Imm(0));
                true
            }
            I::Copy { rd, rs } => {
                let (rd, rs) = (r(rd)?, r(rs)?);
                if rd != rs {
                    a.mov(Flags::Keep, rd, Op2::r(rs));
                }
                true
            }
            I::Call { to, .. } => {
                match to {
                    To::Sym(s) => a.bl(s),
                    To::Ext(n) => {
                        let s = cx.ext(n);
                        a.bl(s);
                    }
                    To::R(v) => a.blx(r(v)?),
                }
                true
            }
            I::Bind(l) => {
                a.bind(labels[l.0 as usize]);
                true
            }
            I::B(l) => {
                a.b(labels[l.0 as usize]);
                true
            }
            I::Bc(c, l) => {
                a.bcond(c, labels[l.0 as usize]);
                true
            }
            I::Cbz { nz, rn, l } => {
                let rn = r(rn)?;
                if rn.low() {
                    a.cbz(nz, rn, labels[l.0 as usize]);
                } else {
                    a.cmp(rn, Op2::Imm(0));
                    a.bcond(if nz { Cond::Ne } else { Cond::Eq }, labels[l.0 as usize]);
                }
                true
            }
            I::Table { rn, ref ls } => {
                let ts: Vec<Label> = ls.iter().map(|l| labels[l.0 as usize]).collect();
                a.table(r(rn)?, &ts);
                true
            }
            I::Ret { .. } => {
                frame.epilogue(&mut a);
                true
            }
            I::Udf => {
                a.udf(0);
                true
            }
            I::Cmp64Eq { a0, a1, b0, b1 } => {
                a.cmp(r(a0)?, Op2::r(r(b0)?));
                a.it(Cond::Eq, &[]);
                a.cmp(r(a1)?, Op2::r(r(b1)?));
                true
            }
        };
        if !ok {
            return Err(err("lir: an instruction without an encoding"));
        }
    }
    Ok(a.finish())
}

/// rd = rb + o, for o up to 1 MiB.
fn lea(a: &mut Asm, fl: Flags, rd: Reg, rb: Reg, o: i32) -> R<()> {
    if o == 0 {
        if rd != rb {
            a.mov(Flags::Keep, rd, Op2::r(rb));
        }
        return Ok(());
    }
    if a.dp(Dp::Add, fl, rd, rb, Op2::Imm(o as u32)) {
        return Ok(());
    }
    if !(0..1 << 20).contains(&o) {
        return Err(err("lir: an offset over 1 MiB"));
    }
    let ok = a.dp(Dp::Add, fl, rd, rb, Op2::Imm((o & !0xfff) as u32)) && a.dp(Dp::Add, fl, rd, rd, Op2::Imm((o & 0xfff) as u32));
    if ok {
        Ok(())
    } else {
        Err(err("lir: no encoding for an address offset"))
    }
}
