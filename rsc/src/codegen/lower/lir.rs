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
//! [`allocate`] first tidies the branches (jump threading, fall-through
//! branches and dead labels out) and folds copies between registers
//! that are each defined once. Then it is linear scan over live
//! intervals with holes (Wimmer and Mössenböck, without interval
//! splitting): block liveness by backward dataflow over the registers
//! live across a block boundary, then each register's ranges, sorted, in
//! one array; r0-r3 and r12 go to intervals that no call clobbers,
//! r4-r11 to the rest. The scan keeps each register's occupants (the
//! active one, the inactive ones) with a heap of their next changes. When
//! the registers run out, the cheapest intervals (uses weighted by loop
//! depth, per position held) are spilled: each use loads into a new
//! short-lived register and each definition stores one (or, for a
//! register defined once by a constant or a frame address, each use
//! makes it again, with no slot), and the allocation runs again. Its working memory ([`Scratch`]) is reused
//! from body to body.
//!
//! [`emit`] lays out the frame (the callee-saved registers used, lr
//! when there is a call that returns, spill and memory slots, outgoing
//! arguments: a leaf that needs none of them has no frame at all) and
//! encodes. A function that would have a frame only for its calls, each
//! of them in tail position, branches to them instead (`b.w`) and has
//! none.
//! Instructions that leave the flags alone are encoded so whenever the
//! flags are live across them.

use alloc::collections::BinaryHeap;
use alloc::vec;
use alloc::vec::Vec;
use core::cmp::Reverse;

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
    /// at `[rn, rm, lsl #sh]` (sh 0..=3): an element of an array
    LdX { m: Mem, rt: V, rn: V, rm: V, sh: u8 },
    StX { m: Mem, rt: V, rn: V, rm: V, sh: u8 },
    /// ldm (`load`) or stm: n words (1..=4) at rn to or from rs[..n],
    /// in the order of their physical registers, as ldm/stm list them;
    /// `wb`: rn moves past them (and is defined too). Only for a copy,
    /// whose ldm and stm use the same registers (spill code would break
    /// that: they are `tiny`).
    Ldstm { load: bool, rn: V, rs: [V; 4], n: u8, wb: bool },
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
    Table { rn: V, ls: alloc::boxed::Box<[Lab]> },
    /// the epilogue; uses r0..n
    Ret { n: u8 },
    Udf,
    /// cmp a0, b0; it eq; cmpeq a1, b1
    Cmp64Eq { a0: V, a1: V, b0: V, b1: V },
}

const CLOBBERS: [u32; 6] = [0, 1, 2, 3, 12, 14];

/// The registers of an instruction, (reg, is a definition), uses first:
/// one table for both walks, by `&mut` ([`I::visit`]) and by `&`
/// ([`I::regs`]).
macro_rules! walk {
    ($ins:expr, $f:ident $(, $m:tt)?) => {
        match $ins {
            I::Dp { rd, rn, b, .. } => {
                $f(rn, false);
                if let B2::R(v) | B2::Sh(v, _) = b {
                    $f(v, false);
                }
                $f(rd, true);
            }
            I::Mvn { rd, rm } | I::Shift { rd, rm, .. } | I::Ext { rd, rm, .. } => {
                $f(rm, false);
                $f(rd, true);
            }
            I::Test { rn, b, .. } => {
                $f(rn, false);
                if let B2::R(v) | B2::Sh(v, _) = b {
                    $f(v, false);
                }
            }
            I::ShiftReg { rd, rn, rm, .. } | I::Mul { rd, rn, rm } | I::Div { rd, rn, rm, .. } => {
                $f(rn, false);
                $f(rm, false);
                $f(rd, true);
            }
            I::Imm { rd, .. } | I::Addr { rd, .. } | I::SetCond { rd, .. } => $f(rd, true),
            I::Lea { rd, base: b, .. } => {
                if let Base::R(v) = b {
                    $f(v, false);
                }
                $f(rd, true);
            }
            I::Mla { rd, rn, rm, ra } | I::Mls { rd, rn, rm, ra } => {
                $f(rn, false);
                $f(rm, false);
                $f(ra, false);
                $f(rd, true);
            }
            I::Mull { lo, hi, rn, rm, .. } => {
                $f(rn, false);
                $f(rm, false);
                $f(lo, true);
                $f(hi, true);
            }
            I::Ld { rt, base: b, .. } => {
                if let Base::R(v) = b {
                    $f(v, false);
                }
                $f(rt, true);
            }
            I::St { rt, base: b, .. } => {
                $f(rt, false);
                if let Base::R(v) = b {
                    $f(v, false);
                }
            }
            I::LdX { rt, rn, rm, .. } => {
                $f(rn, false);
                $f(rm, false);
                $f(rt, true);
            }
            I::StX { rt, rn, rm, .. } => {
                $f(rt, false);
                $f(rn, false);
                $f(rm, false);
            }
            I::Copy { rd, rs } => {
                $f(rs, false);
                $f(rd, true);
            }
            I::Ldstm { load, rn, rs, n, wb } => {
                $f(rn, false);
                for k in 0..*n as usize {
                    $f(&$($m)? rs[k], *load);
                }
                if *wb {
                    $f(rn, true);
                }
            }
            I::Call { to, uses, noret } => {
                if let To::R(v) = to {
                    $f(v, false);
                }
                for k in 0..4 {
                    if *uses & (1 << k) != 0 {
                        $f(&$($m)? V(k), false);
                    }
                }
                if !*noret {
                    for r in CLOBBERS {
                        $f(&$($m)? V(r), true);
                    }
                }
            }
            I::Cbz { rn, .. } | I::Table { rn, .. } => $f(rn, false),
            I::Ret { n } => {
                for k in 0..*n as u32 {
                    $f(&$($m)? V(k), false);
                }
            }
            I::Cmp64Eq { a0, a1, b0, b1 } => {
                $f(a0, false);
                $f(b0, false);
                $f(a1, false);
                $f(b1, false);
            }
            I::Bind(_) | I::B(_) | I::Bc(..) | I::Udf => {}
        }
    };
}

impl I {
    /// Visit the registers: (reg, is a definition). Uses come first.
    /// (Through `dyn`: one copy of the match, not one per caller.)
    pub fn visit(&mut self, f: &mut dyn FnMut(&mut V, bool)) {
        walk!(self, f, mut)
    }

    fn regs(&self, f: &mut dyn FnMut(V, bool)) {
        let mut g = |v: &V, d: bool| f(*v, d);
        walk!(self, g)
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

    fn targets_mut(&mut self, f: &mut dyn FnMut(&mut Lab)) {
        match self {
            I::B(l) | I::Bc(_, l) | I::Cbz { l, .. } => f(l),
            I::Table { ls, .. } => ls.iter_mut().for_each(f),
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
    /// Past 2048 instructions the code grows by a quarter, not double: a
    /// big function's copy holds the old and the new, about twice the
    /// code, not three times (at the peak of its compile). From 256 it
    /// made a smaller big fn's peak worse (std_iter_closures: +20 KiB).
    pub fn push(&mut self, i: I) {
        let n = self.code.len();
        if n == self.code.capacity() && n >= 2048 {
            self.code.reserve_exact(n / 4);
        }
        self.code.push(i);
    }
}

// ----------------------------------------------------------------------
// liveness

const NONE: u32 = u32::MAX;

/// The working memory of liveness and allocation. The lowering keeps one
/// across functions and allocation rounds, so each function reuses the
/// vectors of those before it.
#[derive(Default)]
pub struct Scratch {
    /// basic blocks as instruction ranges [from, to)
    blocks: Vec<(u32, u32)>,
    /// each block's successors: succ[succ_at[b]..succ_at[b + 1]]
    succ: Vec<u32>,
    succ_at: Vec<u32>,
    /// each instruction's registers, uses first: ops[ops_at[i]..ops_at[i + 1]],
    /// as v << 1 | (1 for a definition)
    ops: Vec<u32>,
    ops_at: Vec<u32>,
    /// the block each label starts; the instruction that binds it
    lab_block: Vec<u32>,
    lab_at: Vec<u32>,
    /// registers live across a block boundary ("global"), numbered
    /// densely: gidx[v], and back: gv[g]
    gidx: Vec<u32>,
    gv: Vec<u32>,
    /// the block a register was first seen in, and last defined in
    seen: Vec<u32>,
    defd: Vec<u32>,
    /// sparse liveness ([`ranges`]): per global register, the blocks that
    /// define it (2b + 0) and those it is live into from their own uses
    /// (2b + 1); per block, its predecessors and the registers live out
    /// of it (lo); all as CSR (x[x_at[k]..x_at[k + 1]], [`csr`]), built
    /// from `pairs`
    pairs: Vec<u64>,
    du: Vec<u32>,
    du_at: Vec<u32>,
    pred: Vec<u32>,
    pred_at: Vec<u32>,
    lo: Vec<u32>,
    lo_at: Vec<u32>,
    /// per block, the global register last marked live into it, live
    /// out of it and defined in it (3b, 3b + 1, 3b + 2); the blocks still
    /// to walk back from
    mark: Vec<u32>,
    wl: Vec<u32>,
    /// ranges while they are built (backward): (from, to, the next range
    /// of the same register, higher up), from each register's head
    raw: Vec<(u32, u32, u32)>,
    head: Vec<u32>,
    /// each register's ranges, inclusive and ascending: seg[at[v]..at[v + 1]]
    seg: Vec<(u32, u32)>,
    at: Vec<u32>,
    /// loop depth of each instruction
    dep: Vec<u32>,
    dd: Vec<i32>,
    weight: Vec<u64>,
    /// each register's definitions (up to 255)
    ndef: Vec<u8>,
    partner: Vec<Option<V>>,
    /// the intervals to allocate, as start << 32 | register, sorted
    order: Vec<u64>,
    /// each register's inactive occupants
    inact: [Vec<usize>; 16],
    heap: BinaryHeap<Reverse<(u32, u32)>>,
    /// for an active interval, the end of the range it is in; for an
    /// inactive one, where its next range starts
    nx: Vec<u32>,
    spilled: Vec<usize>,
}

/// Bytes a Vec holds.
fn cap<T>(v: &Vec<T>) -> usize {
    v.capacity() * core::mem::size_of::<T>()
}

impl Scratch {
    /// The bytes held by the buffers that grow with a function.
    fn bytes(&self) -> usize {
        cap(&self.blocks)
            + cap(&self.succ)
            + cap(&self.succ_at)
            + cap(&self.ops)
            + cap(&self.ops_at)
            + cap(&self.lab_block)
            + cap(&self.lab_at)
            + cap(&self.gidx)
            + cap(&self.gv)
            + cap(&self.seen)
            + cap(&self.defd)
            + cap(&self.pairs)
            + cap(&self.du)
            + cap(&self.du_at)
            + cap(&self.pred)
            + cap(&self.pred_at)
            + cap(&self.lo)
            + cap(&self.lo_at)
            + cap(&self.mark)
            + cap(&self.wl)
            + cap(&self.raw)
            + cap(&self.head)
            + cap(&self.seg)
            + cap(&self.at)
            + cap(&self.dep)
            + cap(&self.dd)
            + cap(&self.weight)
            + cap(&self.ndef)
            + cap(&self.partner)
            + cap(&self.order)
            + cap(&self.nx)
    }

    /// Let go of the memory of an unusually large function, so that it
    /// doesn't stay allocated for the rest of the crate.
    pub fn trim(&mut self) {
        if self.bytes() > BIG {
            *self = Scratch::default();
        }
    }

    /// In a large function, let go of what liveness needed once the
    /// ranges are made: the scan doesn't need it, and it would add to the
    /// scan's peak.
    fn after_ranges(&mut self, big: bool) {
        if big || self.bytes() > BIG {
            for v in [&mut self.blocks] {
                *v = Vec::new();
            }
            for v in [&mut self.succ, &mut self.succ_at, &mut self.ops, &mut self.ops_at, &mut self.lab_block, &mut self.lab_at] {
                *v = Vec::new();
            }
            for v in [&mut self.gidx, &mut self.gv, &mut self.seen, &mut self.defd, &mut self.head, &mut self.dep] {
                *v = Vec::new();
            }
            self.pairs = Vec::new();
            for v in [&mut self.du, &mut self.du_at, &mut self.pred, &mut self.pred_at, &mut self.lo, &mut self.lo_at, &mut self.mark, &mut self.wl] {
                *v = Vec::new();
            }
            self.raw = Vec::new();
            self.dd = Vec::new();
        }
    }
}

/// What a function's working memory may hold on to between functions.
const BIG: usize = 64 * 1024;

/// Each instruction's registers into `s.ops`, and on the way each
/// register's uses weighted by loop depth (`s.weight`, from
/// [`depths`]) and its copy partner (`s.partner`).
fn operands(s: &mut Scratch, code: &[I], n: usize) {
    s.ops.clear();
    s.ops_at.clear();
    // exactly (a big function's tables are at the peak of its compile)
    let mut k = 0;
    for ins in code {
        ins.regs(&mut |_, _| k += 1);
    }
    s.ops.reserve_exact(k);
    s.ops_at.reserve_exact(code.len() + 1);
    s.weight.clear();
    s.weight.resize(n, 0);
    s.ndef.clear();
    s.ndef.resize(n, 0);
    s.partner.clear();
    s.partner.resize(n, None);
    let (ops, weight, ndef, partner) = (&mut s.ops, &mut s.weight, &mut s.ndef, &mut s.partner);
    for (ins, &d) in code.iter().zip(s.dep.iter()) {
        s.ops_at.push(ops.len() as u32);
        let w = 1u64 << (3 * d.min(5));
        ins.regs(&mut |v, def| {
            ops.push(v.0 << 1 | def as u32);
            weight[v.0 as usize] += w;
            ndef[v.0 as usize] = ndef[v.0 as usize].saturating_add(def as u8);
        });
        if let I::Copy { rd, rs } = *ins {
            if rd.0 >= NPHYS && (partner[rd.0 as usize].is_none() || rs.0 < NPHYS) {
                partner[rd.0 as usize] = Some(rs);
            }
            if rs.0 >= NPHYS && (partner[rs.0 as usize].is_none() || rd.0 < NPHYS) {
                partner[rs.0 as usize] = Some(rd);
            }
        }
    }
    s.ops_at.push(ops.len() as u32);
}

fn cfg(s: &mut Scratch, code: &[I], nlab: u32) {
    s.blocks.clear();
    let mut start = 0;
    for (i, ins) in code.iter().enumerate() {
        if let I::Bind(_) = ins {
            if i > start {
                s.blocks.push((start as u32, i as u32));
                start = i;
            }
        }
        if ins.ends() {
            s.blocks.push((start as u32, i as u32 + 1));
            start = i + 1;
        }
    }
    if start < code.len() {
        s.blocks.push((start as u32, code.len() as u32));
    }
    s.lab_block.clear();
    s.lab_block.resize(nlab as usize, NONE);
    for (bi, &(f, _)) in s.blocks.iter().enumerate() {
        if let I::Bind(l) = code[f as usize] {
            s.lab_block[l.0 as usize] = bi as u32;
        }
    }
    s.succ.clear();
    s.succ_at.clear();
    let nb = s.blocks.len();
    for bi in 0..nb {
        let from = s.succ.len();
        s.succ_at.push(from as u32);
        let last = &code[s.blocks[bi].1 as usize - 1];
        let (succ, lab_block) = (&mut s.succ, &s.lab_block);
        last.targets(&mut |l| {
            let b = lab_block[l.0 as usize];
            if b != NONE && !succ[from..].contains(&b) {
                succ.push(b);
            }
        });
        let next = bi as u32 + 1;
        if last.falls() && (next as usize) < nb && !s.succ[from..].contains(&next) {
            s.succ.push(next);
        }
    }
    s.succ_at.push(s.succ.len() as u32);
}

/// The ranges of every register (physical ones included), from block
/// liveness, into `s.seg`/`s.at`. Only the registers live across a
/// block boundary take part in the dataflow; the rest live inside one
/// block. Ranges are built backward, so each register's come in
/// descending order, chained from its head: the lowest first.
/// Whether the function is big (`ranges` let go of some tables early).
fn ranges(s: &mut Scratch, nv: u32) -> bool {
    let n = nv as usize;
    let nb = s.blocks.len();
    // the global registers: seen in two blocks, or read in a block before
    // it defines them (so maybe live into it)
    s.gidx.clear();
    s.gidx.resize(n, NONE);
    s.seen.clear();
    s.seen.resize(n, NONE);
    s.defd.clear();
    s.defd.resize(n, NONE);
    s.gv.clear();
    for bi in 0..nb {
        let (f, t) = s.blocks[bi];
        let b = bi as u32;
        let (gidx, gv, seen, defd) = (&mut s.gidx, &mut s.gv, &mut s.seen, &mut s.defd);
        for &o in &s.ops[s.ops_at[f as usize] as usize..s.ops_at[t as usize] as usize] {
            {
                let (v, def) = ((o >> 1) as usize, o & 1 != 0);
                let global = (seen[v] != NONE && seen[v] != b) || (!def && defd[v] != b);
                if seen[v] == NONE {
                    seen[v] = b;
                }
                if def {
                    defd[v] = b;
                }
                if global && gidx[v] == NONE {
                    gidx[v] = gv.len() as u32;
                    gv.push(v as u32);
                }
            }
        }
    }
    // liveness, sparse: each global register is live into the blocks it
    // is read in before any definition there, and from each block it is
    // live into, back through predecessors that don't define it. The
    // work is what is live, not blocks times registers (a dense bitset
    // per block grows as the square of a function: a generated 400k-line
    // body took a minute and hundreds of MiB)
    let ng = s.gv.len();
    for x in [&mut s.seen, &mut s.defd] {
        x.clear();
        x.resize(ng, NONE);
    }
    s.pairs.clear();
    for bi in 0..nb {
        let (f, t) = s.blocks[bi];
        let b = bi as u32;
        for &o in &s.ops[s.ops_at[f as usize] as usize..s.ops_at[t as usize] as usize] {
            let g = s.gidx[(o >> 1) as usize];
            if g == NONE {
                continue;
            }
            let (g, key) = (g as usize, (g as u64) << 32 | 2 * b as u64);
            if o & 1 != 0 {
                if s.defd[g] != b {
                    s.defd[g] = b;
                    s.pairs.push(key);
                }
            } else if s.defd[g] != b && s.seen[g] != b {
                s.seen[g] = b;
                s.pairs.push(key + 1);
            }
        }
    }
    csr(&s.pairs, ng, &mut s.du_at, &mut s.du);
    s.pairs.clear();
    for bi in 0..nb {
        for &x in &s.succ[s.succ_at[bi] as usize..s.succ_at[bi + 1] as usize] {
            s.pairs.push((x as u64) << 32 | bi as u64);
        }
    }
    csr(&s.pairs, nb, &mut s.pred_at, &mut s.pred);
    s.mark.clear();
    s.mark.resize(3 * nb, NONE);
    s.pairs.clear();
    for g in 0..ng {
        let gg = g as u32;
        s.wl.clear();
        for &x in &s.du[s.du_at[g] as usize..s.du_at[g + 1] as usize] {
            // a definition marks its block; a use is live into it
            let b = x / 2;
            s.mark[3 * b as usize + 2 - 2 * (x as usize & 1)] = gg;
            if x & 1 != 0 {
                s.wl.push(b);
            }
        }
        let m = &mut s.mark;
        while let Some(b) = s.wl.pop() {
            for &p in &s.pred[s.pred_at[b as usize] as usize..s.pred_at[b as usize + 1] as usize] {
                let q = 3 * p as usize;
                if m[q + 1] != gg {
                    m[q + 1] = gg;
                    s.pairs.push((p as u64) << 32 | s.gv[g] as u64);
                }
                if m[q + 2] != gg && m[q] != gg {
                    m[q] = gg;
                    s.wl.push(p);
                }
            }
        }
    }
    csr(&s.pairs, nb, &mut s.lo_at, &mut s.lo);
    // a big function: let go of what liveness is done with before the
    // ranges are made (they are this step's peak)
    let big = s.bytes() > BIG;
    if big {
        for v in [&mut s.gidx, &mut s.gv, &mut s.seen, &mut s.defd, &mut s.du, &mut s.du_at, &mut s.pred, &mut s.pred_at, &mut s.mark, &mut s.wl] {
            *v = Vec::new();
        }
        s.pairs = Vec::new();
    }
    s.raw.clear();
    s.head.clear();
    s.head.resize(n, NONE);
    s.at.clear();
    s.at.resize(n + 1, 0);
    let (raw, head, cnt) = (&mut s.raw, &mut s.head, &mut s.at);
    fn add(raw: &mut Vec<(u32, u32, u32)>, head: &mut [u32], cnt: &mut [u32], v: usize, from: u32, to: u32) {
        let h = head[v];
        if h != NONE {
            let last = &mut raw[h as usize];
            if last.0 <= to + 1 {
                last.0 = last.0.min(from);
                last.1 = last.1.max(to);
                return;
            }
        }
        head[v] = raw.len() as u32;
        raw.push((from, to, h));
        cnt[v] += 1;
    }
    for bi in (0..nb).rev() {
        let (f, t) = s.blocks[bi];
        let (bf, bt) = (2 * f, 2 * t - 1);
        // live out: the whole block, cut at a definition below
        for &v in &s.lo[s.lo_at[bi] as usize..s.lo_at[bi + 1] as usize] {
            add(raw, head, cnt, v as usize, bf, bt);
        }
        for i in (f..t).rev() {
            let p = 2 * i;
            let ops = &s.ops[s.ops_at[i as usize] as usize..s.ops_at[i as usize + 1] as usize];
            // definitions, then uses
            for &o in ops {
                if o & 1 != 0 {
                    let v = (o >> 1) as usize;
                    let h = head[v];
                    if h != NONE && raw[h as usize].0 <= p + 1 && p + 1 <= raw[h as usize].1 {
                        raw[h as usize].0 = p + 1;
                    } else {
                        head[v] = raw.len() as u32;
                        raw.push((p + 1, p + 1, h));
                        cnt[v] += 1;
                    }
                }
            }
            for &o in ops {
                if o & 1 == 0 {
                    add(raw, head, cnt, (o >> 1) as usize, bf, p);
                }
            }
        }
    }
    if big {
        for v in [&mut s.ops, &mut s.ops_at, &mut s.lo, &mut s.lo_at] {
            *v = Vec::new();
        }
    }
    // counts to offsets, then each chain in order
    let mut sum = 0;
    for v in 0..n {
        let c = cnt[v];
        cnt[v] = sum;
        sum += c;
    }
    cnt[n] = sum;
    s.seg.clear();
    s.seg.resize(sum as usize, (0, 0));
    for v in 0..n {
        let (mut h, mut k) = (head[v], cnt[v] as usize);
        while h != NONE {
            let r = raw[h as usize];
            s.seg[k] = (r.0, r.1);
            k += 1;
            h = r.2;
        }
    }
    big
}


/// `pairs` (key << 32 | value, key < n) as CSR: the values of key k are
/// val[at[k]..at[k + 1]], in the order they came (a counting sort).
fn csr(pairs: &[u64], n: usize, at: &mut Vec<u32>, val: &mut Vec<u32>) {
    at.clear();
    at.resize(n + 1, 0);
    for &p in pairs {
        at[(p >> 32) as usize + 1] += 1;
    }
    for k in 0..n {
        at[k + 1] += at[k];
    }
    val.clear();
    val.resize(pairs.len(), 0);
    for &p in pairs {
        let k = (p >> 32) as usize;
        val[at[k] as usize] = p as u32;
        at[k] += 1;
    }
    // each at[k] is now the next key's start: shift back
    for k in (0..n).rev() {
        at[k + 1] = at[k];
    }
    at[0] = 0;
}

/// Whether two registers' ranges share a position.
fn meet(a: &[(u32, u32)], b: &[(u32, u32)]) -> bool {
    if a.is_empty() || b.is_empty() {
        return false;
    }
    let mut i = a.partition_point(|x| x.1 < b[0].0);
    let mut j = 0;
    while i < a.len() && j < b.len() {
        let (x, y) = (a[i], b[j]);
        if x.1 < y.0 {
            i += 1;
        } else if y.1 < x.0 {
            j += 1;
        } else {
            return true;
        }
    }
    false
}

/// Loop depth of each instruction, approximated from back edges in the
/// linear order (a branch to an earlier label).
fn depths(s: &mut Scratch, code: &[I], nlab: u32) {
    s.lab_at.clear();
    s.lab_at.resize(nlab as usize, NONE);
    for (i, ins) in code.iter().enumerate() {
        if let I::Bind(l) = ins {
            s.lab_at[l.0 as usize] = i as u32;
        }
    }
    s.dd.clear();
    s.dd.resize(code.len() + 1, 0);
    let (at, d) = (&s.lab_at, &mut s.dd);
    for (i, ins) in code.iter().enumerate() {
        ins.targets(&mut |l| {
            let t = at[l.0 as usize];
            if t != NONE && t as usize <= i {
                d[t as usize] += 1;
                d[i + 1] -= 1;
            }
        });
    }
    s.dep.clear();
    let mut c = 0;
    for x in s.dd.iter().take(code.len()) {
        c += x;
        s.dep.push(c.max(0) as u32);
    }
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

/// Branch cleanups, before allocation: a branch to a block that only
/// branches on goes straight to where it goes; then a branch to the next
/// instruction goes (control falls through), and so do labels nothing
/// branches to and code nothing reaches. Fewer, longer blocks for
/// liveness, and the forwarding blocks' own branches leave the code.
fn tidy(f: &mut Func, s: &mut Scratch) -> bool {
    let nl = f.nlab as usize;
    // where a block that is only `Bind(l); B(m)` sends control
    let fwd = &mut s.lab_at;
    fwd.clear();
    fwd.resize(nl, NONE);
    for w in f.code.windows(2) {
        if let [I::Bind(l), I::B(m)] = w {
            if l != m {
                fwd[l.0 as usize] = m.0;
            }
        }
    }
    // retarget (a chain of them, up to a bound: a cycle of forwarding
    // blocks, an empty loop, stays a loop), and count what branches
    // to each label
    let refs = &mut s.dd;
    refs.clear();
    refs.resize(nl, 0);
    for ins in f.code.iter_mut() {
        ins.targets_mut(&mut |l| {
            let mut k = 0;
            while fwd[l.0 as usize] != NONE && k < 8 {
                *l = Lab(fwd[l.0 as usize]);
                k += 1;
            }
            refs[l.0 as usize] += 1;
        });
    }
    let code = &mut f.code;
    // compact in place: what stays moves down to `out`
    let mut out = 0;
    let mut dead = false;
    for i in 0..code.len() {
        let keep = match code[i] {
            I::Bind(l) => {
                if refs[l.0 as usize] == 0 {
                    false
                } else {
                    dead = false;
                    true
                }
            }
            _ if dead => false,
            I::B(l) if binds(&code[i + 1..], l) => {
                refs[l.0 as usize] -= 1;
                false
            }
            ref ins => {
                dead = !ins.falls();
                true
            }
        };
        if keep {
            code.swap(out, i);
            out += 1;
        }
    }
    code.truncate(out);
    // a conditional branch over an unconditional one (adjacent now that
    // the forwarding blocks are out): the opposite condition to the far
    // label, falling through to the near one
    let mut any = false;
    for i in 0..code.len().saturating_sub(2) {
        if let (&I::Bc(c, l1), &I::B(l2)) = (&code[i], &code[i + 1]) {
            if c != Cond::Al && binds(&code[i + 2..], l1) {
                code[i] = I::Bc(c.invert(), l2);
                code[i + 1] = GONE;
                any = true;
            }
        }
    }
    any
}

/// An instruction to delete: a copy to itself, which [`coalesce`] drops.
/// The error that asks for an allocation with r12 reserved (a frame too
/// large for an immediate offset, or a far store): the caller retries.
pub const NO_R12: &str = "lir: needs r12 reserved";

const GONE: I = I::Copy { rd: V(0), rs: V(0) };

/// Whether `l` is among the labels bound at the start of `code`.
fn binds(code: &[I], l: Lab) -> bool {
    code.iter().take_while(|x| matches!(x, I::Bind(_))).any(|x| matches!(x, I::Bind(m) if *m == l))
}

/// Drop the instructions whose only effect is a virtual register that
/// nothing reads (a fat pointer's unused word, a value computed for a
/// path that doesn't need it), to a fixpoint: their operands may die
/// with them. Flag setters, stores, calls and the physical registers'
/// definitions stay.
fn dce(f: &mut Func, s: &mut Scratch) -> bool {
    let mut any = false;
    loop {
        let uses = &mut s.nx;
        reg_counts(&f.code, f.nv as usize, uses);
        let mut more = false;
        for ins in f.code.iter_mut() {
            let pure = matches!(
                ins,
                I::Dp { s: false, .. }
                    | I::Mvn { .. }
                    | I::Shift { s: false, .. }
                    | I::ShiftReg { s: false, .. }
                    | I::Imm { .. }
                    | I::Addr { .. }
                    | I::Lea { .. }
                    | I::Mul { .. }
                    | I::Mla { .. }
                    | I::Mls { .. }
                    | I::Mull { .. }
                    | I::Ext { .. }
                    | I::Ld { .. }
                    | I::LdX { .. }
                    | I::Copy { .. }
                    | I::SetCond { .. }
            );
            if !pure || matches!(*ins, I::Copy { rd, rs } if rd == rs) {
                continue;
            }
            let mut dead = true;
            ins.regs(&mut |v, def| {
                if def && (v.0 < NPHYS || uses[v.0 as usize] & 0xffff != 0) {
                    dead = false;
                }
            });
            if dead {
                *ins = GONE;
                more = true;
            }
        }
        if !more {
            return any;
        }
        any = true;
    }
}

/// Per register: its definitions (<< 16) plus its uses.
fn reg_counts(code: &[I], n: usize, out: &mut Vec<u32>) {
    out.clear();
    out.resize(n, 0);
    for ins in code {
        ins.regs(&mut |v, def| out[v.0 as usize] += if def { 1 << 16 } else { 1 });
    }
}

/// `t = rn + (rm << sh); ldr/str rt, [t]` with t used nowhere else: one
/// `ldr/str rt, [rn, rm, lsl #sh]` (an array element at a variable index).
fn fuse_index(f: &mut Func, s: &mut Scratch) -> bool {
    let uses = &mut s.nx;
    reg_counts(&f.code, f.nv as usize, uses);
    let code = &mut f.code;
    let mut any = false;
    for i in 0..code.len().saturating_sub(1) {
        let I::Dp { op: Dp::Add, s: false, rd: t, rn, b } = code[i] else { continue };
        let (rm, sh) = match b {
            B2::R(rm) => (rm, 0),
            B2::Sh(rm, Shift { kind: ShiftKind::Lsl, amt }) if amt <= 3 => (rm, amt),
            _ => continue,
        };
        // t: one definition and one use, the access's base
        if t.0 < 16 || uses[t.0 as usize] != 1 << 16 | 1 || rn == t || rm == t || rm.0 < 16 && rm.0 > 12 {
            continue;
        }
        let x = match code[i + 1] {
            I::Ld { m, rt, base: Base::R(b), off: 0 } if b == t => I::LdX { m, rt, rn, rm, sh },
            I::St { m, rt, base: Base::R(b), off: 0 } if b == t && rt != t => I::StX { m, rt, rn, rm, sh },
            _ => continue,
        };
        code[i] = x;
        code[i + 1] = GONE;
        any = true;
    }
    any
}

/// Fold copies between virtual registers that are each defined once:
/// both hold the same value wherever either is live (a use is always
/// reached by the one definition, so they are in SSA form), so the
/// copy's destination is renamed to its source and the copy goes. A
/// register defined more than once (a loop variable) keeps its copies:
/// they may be snapshots of an earlier value.
/// `gone`: there are [`GONE`] copies to drop in any case.
fn coalesce(f: &mut Func, s: &mut Scratch, gone: bool) {
    let n = f.nv as usize;
    let defs = &mut s.nx;
    reg_counts(&f.code, n, defs);
    let alias = &mut s.at;
    alias.clear();
    alias.extend(0..n as u32);
    let mut any = false;
    for ins in &f.code {
        if let I::Copy { rd, rs } = *ins {
            if rd.0 >= NPHYS && rs.0 >= NPHYS && rd != rs && defs[rd.0 as usize] >> 16 == 1 && defs[rs.0 as usize] >> 16 == 1 {
                alias[rd.0 as usize] = rs.0;
                any = true;
            }
        }
    }
    if !any && !gone {
        return;
    }
    // to the root (chains are acyclic: each link goes to an earlier def)
    for v in 0..n {
        let mut r = alias[v];
        while alias[r as usize] != r {
            r = alias[r as usize];
        }
        alias[v] = r;
    }
    f.code.retain_mut(|ins| {
        ins.visit(&mut |v, _| *v = V(alias[v.0 as usize]));
        !matches!(*ins, I::Copy { rd, rs } if rd == rs)
    });
}

/// Assign a physical register to every virtual one, spilling (and
/// rewriting `f`) as needed. `reserve_r12`: keep r12 for the encoder
/// (frames over 4 KiB). The register of each V, indexed by V.0.
pub fn allocate(f: &mut Func, reserve_r12: bool, s: &mut Scratch) -> R<Vec<Option<Reg>>> {
    let mut slot_of: Vec<Option<u32>> = Vec::new();
    let mut pool = [Reg::R0; 13];
    let mut np = 0;
    for r in POOL {
        if !(reserve_r12 && r == Reg::R12) {
            pool[np] = r;
            np += 1;
        }
    }
    let pool = &pool[..np];
    let g = tidy(f, s);
    let g = dce(f, s) | g;
    let g = fuse_index(f, s) | g;
    coalesce(f, s, g);
    f.code.shrink_to_fit();
    for _round in 0..32 {
        depths(s, &f.code, f.nlab);
        operands(s, &f.code, f.nv as usize);
        cfg(s, &f.code, f.nlab);
        let big = ranges(s, f.nv);
        s.after_ranges(big);
        let n = f.nv as usize;
        f.tiny.resize(n, false);
        let (seg, at) = (&s.seg, &s.at);
        let rs = |v: usize| &seg[at[v] as usize..at[v + 1] as usize];
        let (weight, partner) = (&mut s.weight, &s.partner);
        // what keeping each interval in a register is worth: its uses
        // (by loop depth) per position it holds the register; spilling a
        // short one frees nothing, so the long and sparse go first
        for v in NPHYS as usize..n {
            let r = rs(v);
            weight[v] = if f.tiny[v] || r.is_empty() {
                u64::MAX
            } else {
                let len: u64 = r.iter().map(|r| (r.1 - r.0 + 1) as u64).sum();
                weight[v].saturating_mul(256) / len.max(1)
            };
        }
        let mut reg: Vec<Option<Reg>> = vec![None; n];
        for p in 0..NPHYS as usize {
            reg[p] = Some(Reg(p as u8));
        }
        let (order, inact, heap, spilled, nx) = (&mut s.order, &mut s.inact, &mut s.heap, &mut s.spilled, &mut s.nx);
        nx.clear();
        nx.resize(n, 0);
        // the intervals by start, then number
        order.clear();
        for v in NPHYS as usize..n {
            if let Some(r) = rs(v).first() {
                order.push((r.0 as u64) << 32 | v as u64);
            }
        }
        crate::util::sort_u64(order);
        // each register's occupants: the active interval (covering the
        // current position; at most one) and the inactive ones (in a
        // hole). The heap holds each occupant's next change: when an
        // active one's range ends (2 * (end + 1)) or an inactive one's
        // next range starts (2 * start + 1), so that at one position the
        // registers are let go of before they are taken again.
        let mut act = [usize::MAX; 16];
        for x in inact.iter_mut() {
            x.clear();
        }
        heap.clear();
        spilled.clear();
        for &key in order.iter() {
            let cur = key as u32 as usize;
            let cr = rs(cur);
            let (pos, cend) = (cr[0].0, cr[cr.len() - 1].1);
            while let Some(&Reverse((key, a))) = heap.peek() {
                if key > 2 * pos + 1 {
                    break;
                }
                heap.pop();
                let a = a as usize;
                let Some(r) = reg[a] else { continue }; // spilled since
                let r = r.0 as usize;
                let was = act[r] == a;
                let ra = rs(a);
                let i = ra.partition_point(|x| x.1 < pos);
                if i == ra.len() {
                    // ended
                    if was {
                        act[r] = usize::MAX;
                    } else if let Some(k) = inact[r].iter().position(|&x| x == a) {
                        inact[r].swap_remove(k);
                    }
                } else if ra[i].0 <= pos {
                    if !was {
                        if let Some(k) = inact[r].iter().position(|&x| x == a) {
                            inact[r].swap_remove(k);
                        }
                        act[r] = a;
                    }
                    nx[a] = ra[i].1;
                    heap.push(Reverse((2 * (ra[i].1 + 1), a as u32)));
                } else {
                    if was {
                        act[r] = usize::MAX;
                        inact[r].push(a);
                    }
                    nx[a] = ra[i].0;
                    heap.push(Reverse((2 * ra[i].0 + 1, a as u32)));
                }
            }
            // an inactive interval meets cur only if its next range
            // starts before cur ends
            let meets = |a: usize, nx: &[u32]| nx[a] <= cend && meet(rs(a), cr);
            // r is free for cur when no range of its own meets cur, no
            // active interval holds it, and no inactive one meets cur
            let free = |r: Reg, act: &[usize; 16], inact: &[Vec<usize>; 16], nx: &[u32]| {
                let k = r.0 as usize;
                act[k] == usize::MAX && !meet(rs(k), cr) && !inact[k].iter().any(|&a| meets(a, nx))
            };
            let hint = match partner[cur] {
                Some(p) if p.0 < NPHYS => Some(Reg(p.0 as u8)),
                Some(p) => reg[p.0 as usize],
                None => None,
            };
            let mut pick = None;
            if let Some(h) = hint {
                if pool.contains(&h) && free(h, &act, inact, nx) {
                    pick = Some(h);
                }
            }
            if pick.is_none() {
                pick = pool.iter().copied().find(|&r| free(r, &act, inact, nx));
            }
            let take = |r: Reg, act: &mut [usize; 16], heap: &mut BinaryHeap<Reverse<(u32, u32)>>, nx: &mut [u32], reg: &mut [Option<Reg>]| {
                reg[cur] = Some(r);
                act[r.0 as usize] = cur;
                nx[cur] = cr[0].1;
                heap.push(Reverse((2 * (cr[0].1 + 1), cur as u32)));
            };
            if let Some(r) = pick {
                take(r, &mut act, heap, nx, &mut reg);
                continue;
            }
            // spill (rare): out of the loop
            spill_choice(Sp { cur, cr, cend, pool, seg, at, weight, tiny: f.tiny[cur] }, &mut act, inact, nx, &mut reg, spilled, heap)?;
        }
        if spilled.is_empty() {
            return Ok(reg);
        }
        spill(f, &s.spilled, &s.ndef, &mut slot_of);
    }
    Err(err("lir: allocation diverges"))
}

/// The interval the scan is at, for [`spill_choice`].
struct Sp<'a> {
    cur: usize,
    cr: &'a [(u32, u32)],
    cend: u32,
    pool: &'a [Reg],
    seg: &'a [(u32, u32)],
    at: &'a [u32],
    weight: &'a [u64],
    tiny: bool,
}

/// No register is free for cur: spill the occupants (those meeting cur)
/// of the register they weigh least in, if that is less than cur, and
/// give cur that register; else spill cur. Kept out of the scan's loop
/// (it is rare; the loop's code stays small).
#[cold]
#[inline(never)]
fn spill_choice(
    p: Sp,
    act: &mut [usize; 16],
    inact: &mut [Vec<usize>; 16],
    nx: &mut [u32],
    reg: &mut [Option<Reg>],
    spilled: &mut Vec<usize>,
    heap: &mut BinaryHeap<Reverse<(u32, u32)>>,
) -> R<()> {
    let Sp { cur, cr, cend, pool, seg, at, weight, tiny } = p;
    let rs = |v: usize| &seg[at[v] as usize..at[v + 1] as usize];
    let meets = |a: usize, nx: &[u32]| nx[a] <= cend && meet(rs(a), cr);
    let mut best: Option<(u64, Reg)> = None;
    for &r in pool {
        let k = r.0 as usize;
        if meet(rs(k), cr) {
            continue;
        }
        let mut cost = if act[k] != usize::MAX { weight[act[k]] } else { 0 };
        for &a in &inact[k] {
            if meets(a, nx) {
                cost = cost.saturating_add(weight[a]);
            }
        }
        if best.map_or(true, |(c, _)| cost < c) {
            best = Some((cost, r));
        }
    }
    match best {
        Some((cost, r)) if cost < weight[cur] => {
            let k = r.0 as usize;
            if act[k] != usize::MAX {
                reg[act[k]] = None;
                spilled.push(act[k]);
                act[k] = usize::MAX;
            }
            let mut j = 0;
            while j < inact[k].len() {
                let a = inact[k][j];
                if meets(a, nx) {
                    reg[a] = None;
                    spilled.push(a);
                    inact[k].swap_remove(j);
                } else {
                    j += 1;
                }
            }
            reg[cur] = Some(r);
            act[k] = cur;
            nx[cur] = cr[0].1;
            heap.push(Reverse((2 * (cr[0].1 + 1), cur as u32)));
            Ok(())
        }
        _ => {
            if tiny {
                return Err(err("lir: no registers for spill code"));
            }
            spilled.push(cur);
            Ok(())
        }
    }
}

/// How a spilled register defined once by a constant or a frame
/// address is made again ([`remat_defs`]).
#[derive(Clone, Copy)]
enum Rm {
    Imm(u32),
    Lea(Base, i32),
}

impl Rm {
    fn into(self, rd: V) -> I {
        match self {
            Rm::Imm(v) => I::Imm { rd, v },
            Rm::Lea(base, off) => I::Lea { rd, base, off },
        }
    }
}

/// Rewrite `f` for the registers the scan spilled, giving slots to
/// those that need one. Out of the allocation's loop (rare).
#[cold]
#[inline(never)]
fn spill(f: &mut Func, spilled: &[usize], ndef: &[u8], slot_of: &mut Vec<Option<u32>>) {
    slot_of.resize(f.nv as usize, None);
    let remat = remat_defs(&f.code, spilled, ndef);
    for (k, &v) in spilled.iter().enumerate() {
        if slot_of[v].is_none() && remat[k].is_none() {
            slot_of[v] = Some(f.slot(4, 4));
        }
    }
    spill_rewrite(f, spilled, slot_of, &remat);
}

/// For each spilled register, how to make it again when that is no
/// dearer than a reload: its only definition is a constant (one mov or
/// movw) or a frame address. It is then made before each use, with no
/// slot.
fn remat_defs(code: &[I], spilled: &[usize], ndef: &[u8]) -> Vec<Option<Rm>> {
    let mut idx = vec![u32::MAX; ndef.len()];
    for (k, &v) in spilled.iter().enumerate() {
        if ndef[v] == 1 {
            idx[v] = k as u32;
        }
    }
    let mut out: Vec<Option<Rm>> = vec![None; spilled.len()];
    for ins in code {
        let (rd, rm) = match *ins {
            I::Imm { rd, v } if v <= 0xffff || enc::t2_imm(v).is_some() => (rd, Rm::Imm(v)),
            I::Lea { rd, base: base @ (Base::Slot(_) | Base::In(_) | Base::Out), off } => (rd, Rm::Lea(base, off)),
            _ => continue,
        };
        if let Some(&k) = idx.get(rd.0 as usize).filter(|&&k| k != u32::MAX) {
            out[k as usize] = Some(rm);
        }
    }
    out
}

fn spill_rewrite(f: &mut Func, spilled: &[usize], slot_of: &[Option<u32>], remat: &[Option<Rm>]) {
    // per register: 0 not spilled, 1 in a slot, k + 2 remade from remat[k]
    let mut is = vec![0u32; f.nv as usize];
    for (k, &v) in spilled.iter().enumerate() {
        is[v] = if remat[k].is_some() { k as u32 + 2 } else { 1 };
    }
    let mut code = core::mem::take(&mut f.code);
    // at most a load or a store per mention of a spilled register: reserved
    // once (a doubling Vec held both copies of a big function's code: 100
    // KiB for std_btree's, mapped above the board's ATRANS block top)
    let mut extra = 0;
    for ins in &mut code {
        ins.visit(&mut |v, _| extra += (is[v.0 as usize] != 0) as usize);
    }
    let mut out = Vec::with_capacity(code.len() + extra);
    for mut ins in code {
        // copies to and from a spilled register become the load or store
        if let I::Copy { rd, rs } = ins {
            let (d, s) = (is[rd.0 as usize], is[rs.0 as usize]);
            if d == 1 && s == 0 {
                out.push(I::St { m: Mem::W, rt: rs, base: Base::Slot(slot_of[rd.0 as usize].unwrap()), off: 0 });
                continue;
            }
            if d == 0 && s == 1 {
                out.push(I::Ld { m: Mem::W, rt: rd, base: Base::Slot(slot_of[rs.0 as usize].unwrap()), off: 0 });
                continue;
            }
            if d == 0 && s >= 2 {
                out.push(remat[s as usize - 2].unwrap().into(rd));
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
        let mut gone = false;
        ins.visit(&mut |v, def| {
            let w = is[v.0 as usize];
            if w == 0 {
                return;
            }
            if def && w >= 2 {
                // the definition of a remade register: no longer needed
                gone = true;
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
        if gone {
            continue;
        }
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
                let w = is[m.0 .0 as usize];
                out.push(if w >= 2 {
                    remat[w as usize - 2].unwrap().into(m.1)
                } else {
                    I::Ld { m: Mem::W, rt: m.1, base: Base::Slot(slot_of[m.0 .0 as usize].unwrap()), off: 0 }
                });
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
    let r = |v: V| -> R<Reg> { reg.get(v.0 as usize).copied().flatten().ok_or_else(|| err("lir: unallocated register")) };
    let mut saved = 0u16;
    for x in reg.iter().skip(NPHYS as usize).flatten() {
        if (4..=11).contains(&x.0) {
            saved |= x.bit();
        }
    }
    // a call that never returns needs no lr saved (and a function with
    // no frame keeps sp as aligned as its caller had it)
    let mut calls = f.code.iter().any(|i| matches!(i, I::Call { noret: false, .. }));
    // slots above the outgoing arguments, the small (spill) ones first
    let mut off = f.out;
    let mut slot_off = vec![0u32; f.slots.len()];
    let small = |i: &usize| f.slots[*i].0 <= 4;
    for i in (0..f.slots.len()).filter(small).chain((0..f.slots.len()).filter(|i| !small(i))) {
        let (size, align) = f.slots[i];
        let al = align.max(4);
        off = (off + al - 1) & !(al - 1);
        slot_off[i] = off;
        off += (size + 3) & !3;
    }
    // a function that would have a frame only for its calls, each of
    // them followed by nothing but the return, branches to them instead
    // and has no frame
    let mut tail = Vec::new();
    if calls && saved == 0 && off == 0 {
        tail = tails(&f.code, f.nlab, reg);
        calls = tail.is_empty();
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
        return Err(err(NO_R12));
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
    let mut skip = 0;
    for (i, ins) in f.code.iter().enumerate() {
        if i < skip {
            continue;
        }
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
                        return Err(err(NO_R12));
                    }
                    lea(&mut a, Flags::Keep, t, rb, o & !0xfff)?;
                    if load {
                        a.ldr(m, rt, Addr::Off(t, o & 0xfff))
                    } else {
                        a.str(m, rt, Addr::Off(t, o & 0xfff))
                    }
                }
            }
            I::LdX { m, rt, rn, rm, sh } => a.ldr(m, r(rt)?, Addr::Idx(r(rn)?, r(rm)?, sh)),
            I::StX { m, rt, rn, rm, sh } => a.str(m, r(rt)?, Addr::Idx(r(rn)?, r(rm)?, sh)),
            I::Ldstm { load, rn, rs, n, wb } => {
                let mut list = 0u16;
                for &v in &rs[..n as usize] {
                    list |= r(v)?.bit();
                }
                a.ldstm(load, false, r(rn)?, list, wb)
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
                // a tail call: the code after it that only it reaches is left out
                let t = tail.get(i).map_or(0, |&e| e as usize);
                skip = t;
                let s = match to {
                    To::Sym(s) => s,
                    To::Ext(n) => cx.ext(n),
                    To::R(v) if t != 0 => {
                        a.bx(r(v)?);
                        continue;
                    }
                    To::R(v) => {
                        a.blx(r(v)?);
                        continue;
                    }
                };
                if t != 0 {
                    a.b_sym(s);
                } else {
                    a.bl(s);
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
            return Err(err("lir: no encoding"));
        }
    }
    Ok(a.finish())
}

/// For each call that returns, when every one is in tail position
/// (followed by nothing but moves the allocation made no-ops, branches
/// and labels, then the return): the end of the code after it that
/// only it reaches. Empty when one is not.
fn tails(code: &[I], nlab: u32, reg: &[Option<Reg>]) -> Vec<u32> {
    let mut at = vec![u32::MAX; nlab as usize];
    for (i, ins) in code.iter().enumerate() {
        if let I::Bind(l) = ins {
            at[l.0 as usize] = i as u32;
        }
    }
    let mut tail = vec![0u32; code.len()];
    for (i, ins) in code.iter().enumerate() {
        if !matches!(ins, I::Call { noret: false, .. }) {
            continue;
        }
        let (mut j, mut end) = (i + 1, None);
        for _ in 0..64 {
            match code.get(j) {
                Some(I::Copy { rd, rs }) if reg[rd.0 as usize] == reg[rs.0 as usize] => j += 1,
                Some(I::Bind(_)) => {
                    end.get_or_insert(j);
                    j += 1;
                }
                Some(I::B(l)) => {
                    end.get_or_insert(j + 1);
                    j = at[l.0 as usize] as usize;
                }
                Some(I::Ret { .. }) => {
                    tail[i] = end.unwrap_or(j + 1) as u32;
                    break;
                }
                _ => return Vec::new(),
            }
        }
        if tail[i] == 0 {
            return Vec::new();
        }
    }
    tail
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
        Err(err("lir: address offset not encodable"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// More constants and frame addresses live across a call than there
    /// are callee-saved registers: the spilled ones are made again where
    /// they are used, with no slot and no store; a computed value still
    /// gets a slot.
    #[test]
    fn remat_constants() {
        let mut f = Func::new(FileId(0));
        let buf = f.slot(16, 4);
        let mut vs = Vec::new();
        for k in 0..12u32 {
            let rd = f.v();
            f.push(if k % 3 == 0 { I::Lea { rd, base: Base::Slot(buf), off: 4 * (k as i32 % 4) } } else { I::Imm { rd, v: 1000 + k } });
            vs.push(rd);
        }
        // a value that can't be remade, used as much as any of them
        let x = f.v();
        f.push(I::Copy { rd: x, rs: V(0) });
        f.push(I::Call { to: To::Ext("g"), uses: 0, noret: false });
        let mut acc = x;
        for &v in &vs {
            let t = f.v();
            f.push(I::Dp { op: Dp::Add, s: false, rd: t, rn: acc, b: B2::R(v) });
            acc = t;
        }
        let t = f.v();
        f.push(I::Dp { op: Dp::Add, s: false, rd: t, rn: acc, b: B2::R(x) });
        f.push(I::Copy { rd: V(0), rs: t });
        f.push(I::Ret { n: 1 });
        let mut s = Scratch::default();
        let reg = allocate(&mut f, false, &mut s).unwrap();
        let stores = f.code.iter().filter(|i| matches!(i, I::St { .. })).count();
        // the buffer, and at most the one slot for x
        assert!(f.slots.len() <= 2, "{} slots", f.slots.len());
        assert!(stores <= 1, "{stores} stores");
        // the remade constants are still there, each before its one use
        let imms = f.code.iter().filter(|i| matches!(i, I::Imm { .. } | I::Lea { .. })).count();
        assert_eq!(imms, 12);
        let call = f.code.iter().position(|i| matches!(i, I::Call { .. })).unwrap();
        let remade = f.code[call..].iter().filter(|i| matches!(i, I::Imm { .. } | I::Lea { .. })).count();
        assert!(remade >= 4, "{remade} remade");
        for i in &f.code {
            i.regs(&mut |v, _| assert!(reg[v.0 as usize].is_some()));
        }
    }

    /// A copy's ldm/stm words under pressure (more values live across it
    /// than registers are left): they are never spilled, the others are,
    /// and each ldm and its stm get the same registers.
    #[test]
    fn ldm_stm_under_pressure() {
        let mut f = Func::new(FileId(0));
        let (a, b) = (f.slot(16, 4), f.slot(16, 4));
        let mut live = Vec::new();
        for k in 0..12u32 {
            let rd = f.v();
            f.push(I::Dp { op: Dp::Add, s: false, rd, rn: V(0), b: B2::Imm(k) });
            live.push(rd);
        }
        let (sa, da) = (f.v(), f.v());
        f.push(I::Lea { rd: sa, base: Base::Slot(a), off: 0 });
        f.push(I::Lea { rd: da, base: Base::Slot(b), off: 0 });
        let mut rs = [V(0); 4];
        for r in &mut rs {
            *r = f.v();
            f.tiny.resize(f.nv as usize, false);
            f.tiny[r.0 as usize] = true;
        }
        f.push(I::Ldstm { load: true, rn: sa, rs, n: 4, wb: true });
        f.push(I::Ldstm { load: false, rn: da, rs, n: 4, wb: true });
        let mut acc = live[0];
        for &v in &live[1..] {
            let t = f.v();
            f.push(I::Dp { op: Dp::Add, s: false, rd: t, rn: acc, b: B2::R(v) });
            acc = t;
        }
        f.push(I::Copy { rd: V(0), rs: acc });
        f.push(I::Ret { n: 1 });
        let mut s = Scratch::default();
        let reg = allocate(&mut f, false, &mut s).unwrap();
        let set = |rs: &[V; 4]| rs.iter().fold(0u16, |m, v| m | reg[v.0 as usize].unwrap().bit());
        let sets: Vec<u16> = f.code.iter().filter_map(|i| if let I::Ldstm { rs, .. } = i { Some(set(rs)) } else { None }).collect();
        let (l, st) = (sets[0], sets[1]);
        assert_eq!(l.count_ones(), 4);
        assert_eq!(l, st);
        assert!(f.code.iter().any(|i| matches!(i, I::St { .. })), "nothing spilled: no pressure");
    }

    /// Tail positions: a call followed by a move the allocation made a
    /// no-op, a branch and the return is one, and the move and branch
    /// are left out (up to the first label); one call that is not makes
    /// none of them one.
    #[test]
    fn tail_positions() {
        let call = || I::Call { to: To::Ext("g"), uses: 1, noret: false };
        let mut reg = vec![None; 18];
        for p in 0..16 {
            reg[p] = Some(Reg(p as u8));
        }
        reg[16] = Some(Reg::R0);
        reg[17] = Some(Reg::R4);
        let code = vec![
            I::Cbz { nz: false, rn: V(0), l: Lab(1) },
            call(),                          // 1
            I::Copy { rd: V(16), rs: V(0) }, // 2: r0 = r0
            I::B(Lab(0)),                    // 3
            I::Bind(Lab(1)),                 // 4
            call(),                          // 5: falls into the return
            I::Bind(Lab(0)),                 // 6
            I::Copy { rd: V(0), rs: V(16) },
            I::Ret { n: 1 },
        ];
        let t = tails(&code, 2, &reg);
        assert_eq!((t[1], t[5]), (4, 6));
        // a move that is not a no-op after a call: no tail calls
        let mut c2 = code.clone();
        c2[2] = I::Copy { rd: V(17), rs: V(0) };
        assert!(tails(&c2, 2, &reg).is_empty());
    }
}
