//! IR to LIR: instruction selection over virtual registers.
//!
//! Every scalar local, and every tuple or struct local whose fields are
//! scalars all the way down (a "flat" local), lives in virtual
//! registers: one per word of each scalar leaf, at the leaf's offset in
//! the local's layout. A place projects through them (fields pick
//! leaves) until a `Deref`, after which it is memory at a register base.
//! Values that cross the calling convention (arguments, results) are
//! packed into words and unpacked from them, so a small tuple goes
//! through r0:r1 as its layout has it.
//!
//! Locals that need memory (arrays, enums, address-taken locals, flat
//! ones too large to be flat) get a frame slot, and an argument passed
//! wholly on the stack stays in the caller's argument area. A result
//! returned through memory goes to the address the caller passed in r0.
//! Aggregates are copied word by word (memcpy above 64 bytes); an
//! aggregate argument's stack words are copied as a block when there are
//! many.
//!
//! Selection has no effect on the crate's object: symbols (runtime
//! functions, `rs_loc` records) are named in the LIR and declared only
//! when it is encoded, so a function [`select`] declines ("unsupported")
//! can still go through the slot path.
//!
//! The patterns are the slot path's: fused compare-and-branch, overflow
//! and bounds checks with a branch to a cold block at the end of the
//! function, `tbb`/`tbh` for dense switches, soft-float calls.

use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use super::facts::{Facts, Q};
use super::lir::{AddrK, Base, Func, Lab, To, B2, I, V};
use super::{
    elem_ty, elided, INLINE_COPY, err, forward_plan, hoist_plan, hoistable, is_cmp, is_pow2, op_ty, ovf_kind, place_ty, plain_local, pointee, same, use_counts, Cx, Ret,
    WLoc, L, OV_DIV_ZERO, OV_NEG, OV_REM_ZERO, R,
};
use crate::codegen::layout::Class;
use crate::codegen::thumb::enc::{self, Dp, Ext, Mem, Mull, Test};
use crate::codegen::thumb::{Cond, Flags, Shift, ShiftKind};
use crate::ir::*;
use crate::syntax::ast::Sp;
use crate::ty::{DataDef, FloatTy, IntTy, TyId, TyKind};

const UNSUP: &str = "unsupported: ";

#[cold]
#[inline(never)]
fn unsup(what: &str) -> String {
    let mut s = String::from(UNSUP);
    s.push_str(what);
    s
}

/// Whether an error from [`select`] means "not handled yet".
pub fn unsupported(e: &str) -> bool {
    e.starts_with(UNSUP)
}

/// One scalar of a value: its offset in the value's layout and its
/// words' registers (`w[1]` for an 8-byte scalar or a fat pointer).
#[derive(Clone, Copy, Debug)]
struct Leaf {
    off: u32,
    l: Ll,
    w: [V; 2],
}

/// What a leaf needs of its layout (kept small: leaves are copied a lot).
#[derive(Clone, Copy, Debug)]
struct Ll {
    size: u32,
    class: Class,
}

impl Ll {
    fn of(l: &L) -> Ll {
        Ll { size: l.size, class: l.class }
    }

    fn signed(&self) -> bool {
        matches!(self.class, Class::Int { signed: true, .. })
    }
}

impl Leaf {
    fn words(&self) -> usize {
        if self.l.size > 4 {
            2
        } else {
            1
        }
    }
}

/// Leaves: up to two inline (a scalar, a pair of them), more on the heap.
#[derive(Clone)]
enum Lv {
    In(u8, [Leaf; 2]),
    Heap(Vec<Leaf>),
}

impl Lv {
    fn new() -> Lv {
        Lv::Heap(Vec::new())
    }

    fn one(l: Leaf) -> Lv {
        Lv::In(1, [l, l])
    }

    fn push(&mut self, l: Leaf) {
        match self {
            Lv::In(n, a) if *n < 2 => {
                a[*n as usize] = l;
                *n += 1;
            }
            Lv::In(_, a) => {
                let mut v = Vec::with_capacity(4);
                v.extend_from_slice(a);
                v.push(l);
                *self = Lv::Heap(v);
            }
            Lv::Heap(v) if v.is_empty() => *self = Lv::one(l),
            Lv::Heap(v) => v.push(l),
        }
    }
}

impl core::ops::Deref for Lv {
    type Target = [Leaf];
    fn deref(&self) -> &[Leaf] {
        match self {
            Lv::In(n, a) => &a[..*n as usize],
            Lv::Heap(v) => v,
        }
    }
}

impl core::ops::DerefMut for Lv {
    fn deref_mut(&mut self) -> &mut [Leaf] {
        match self {
            Lv::In(n, a) => &mut a[..*n as usize],
            Lv::Heap(v) => v,
        }
    }
}

impl FromIterator<Leaf> for Lv {
    fn from_iter<T: IntoIterator<Item = Leaf>>(it: T) -> Lv {
        let mut v = Lv::new();
        for l in it {
            v.push(l);
        }
        v
    }
}

impl From<Vec<Leaf>> for Lv {
    fn from(v: Vec<Leaf>) -> Lv {
        if v.len() == 1 {
            Lv::one(v[0])
        } else {
            Lv::Heap(v)
        }
    }
}

type Val = Lv;

enum Pl {
    Regs(Lv),
    Mem { base: Base, off: i32, ty: TyId, v: Option<u32> },
}

/// Where a local lives.
#[derive(Clone)]
enum Home {
    Regs(Lv),
    Mem(Base),
}

/// An operand's value: in registers, or an aggregate left in memory.
enum Value {
    Flat(Val),
    Mem { base: Base, off: i32, ty: TyId },
}

enum Ck {
    Ovf(u32),
    Bounds(V, V),
    /// a constant length: made in the cold block, not kept live
    BoundsK(V, u32),
}

struct Cold {
    lab: Lab,
    kind: Ck,
    loc: (u32, u32),
}

/// The label of a branch on overflow that [`Facts`] shows can't happen
/// (`x + 1`, `x - c`: they go through `ovf_at` alone, which leaves it out).
const NEVER: u32 = u32::MAX;

/// An empty slot of `Sel::ovf_ix` (no check has that span and kind).
const EMPTY: (u64, Lab) = (u64::MAX, Lab(u32::MAX));

/// How a checked operation reports overflow.
#[derive(Clone, Copy)]
enum Ovf {
    Branch(Lab),
    Flag,
}

struct Res {
    lo: V,
    hi: V,
    flag: Option<V>,
}

enum CmpRes {
    Cond(Cond),
    Val(V),
}

struct Sel<'a, 't> {
    cx: &'a mut Cx<'t>,
    body: &'a Body,
    f: Func,
    homes: Vec<Option<Home>>,
    labs: Vec<Lab>,
    /// per block, the block emitted after it ([`block_order`])
    after: Vec<usize>,
    ret: Lab,
    cold: Vec<Cold>,
    /// the overflow cold blocks by check and span start (one per check
    /// site, shared): open addressing, `EMPTY` or (key, label), made on
    /// the first check, a power of two at least twice the blocks (each
    /// check is an `Assert`, a block's terminator); a scan of `cold` per
    /// check is quadratic in a long body
    ovf_ix: Vec<(u64, Lab)>,
    uses: Vec<u32>,
    fwd: Vec<bool>,
    elided: Vec<bool>,
    /// each local's type: the body's, then the pseudo-locals'
    ltys: Vec<TyId>,
    /// the forwarding rewrites ([`super::forward_checked`]), made as the
    /// blocks are selected: the place a rewritten block's last statement
    /// assigns instead, and whether a block's first statement is gone
    fdest: Vec<Option<Place>>,
    skip: Vec<bool>,
    /// hoisted constants and their pseudo-locals
    hoist: Vec<(Const, usize)>,
    /// per block: a switch on a bool that only its predecessors' last
    /// statements define ([`thread_plan`]): (the bool, where true goes,
    /// where false goes)
    thread: Vec<Option<(Local, Bb, Bb)>>,
    /// per local: compared with 0 somewhere ([`zero_tested`])
    ztest: Vec<bool>,
    /// the checks that can't fail
    facts: Facts<'a>,
}

/// The locals that a statement compares with 0 (`t == 0`, `t != 0`) or a
/// switch tests for 0 alone (or for 0 and 1, all it can be): a `t = x %
/// 2^k` used only there can be a mask, whatever x's sign; a niche enum's
/// discriminant (G57) its niche value less `start`.
fn zero_tested(body: &Body) -> Vec<bool> {
    let mut z = alloc::vec![false; body.locals.len()];
    let zero = |o: &Operand| matches!(o, Operand::Const(c) if matches!(c.kind, ConstKind::Int(0)));
    for b in &body.blocks {
        for s in &b.stmts {
            if let StmtKind::Assign(_, Rvalue::BinOp(BinOp::Eq | BinOp::Ne, a, c)) = &s.kind {
                if let (Some(l), true) = (plain_local(a), zero(c)) {
                    z[l.0 as usize] = true;
                }
            }
        }
        if let TermKind::SwitchInt { discr, targets, otherwise } = &b.term.kind {
            // (on 0 and 1 with no other value: 0 is the one tested)
            let only0 = match targets[..] {
                [(0, _)] => true,
                [(0, _), (1, _)] => unreachable_blk(body, *otherwise),
                _ => false,
            };
            if let (Some(l), true) = (plain_local(discr), only0) {
                z[l.0 as usize] = true;
            }
        }
    }
    z
}

/// The blocks that are just `switchInt(t)` on a bool t whose every
/// definition is the last statement of a block that goes to it (`&&`,
/// `||`, a condition's `if`): such a block's predecessor can branch to
/// the switch's targets itself (its compare's flags, its constant), and t
/// needn't be made.
fn thread_plan(cx: &Cx, body: &Body, uses: &[u32]) -> Vec<Option<(Local, Bb, Bb)>> {
    let nb = body.blocks.len();
    let mut defs = vec![0u32; nb];
    for b in &body.blocks {
        let TermKind::Goto(to) = b.term.kind else { continue };
        let Some(Stmt { kind: StmtKind::Assign(p, _), .. }) = b.stmts.last() else { continue };
        let Some(sb) = body.blocks.get(to.0 as usize) else { continue };
        if let TermKind::SwitchInt { discr, .. } = &sb.term.kind {
            if p.proj.is_empty() && plain_local(discr) == Some(p.local) {
                defs[to.0 as usize] += 1;
            }
        }
    }
    let mut t = vec![None; nb];
    for (i, b) in body.blocks.iter().enumerate() {
        if !b.stmts.is_empty() || defs[i] == 0 {
            continue;
        }
        let TermKind::SwitchInt { discr, targets, otherwise } = &b.term.kind else { continue };
        let Some(l) = plain_local(discr) else { continue };
        let Some(d) = body.locals.get(l.0 as usize) else { continue };
        if !matches!(cx.tcx.kind(d.ty), TyKind::Bool) || targets.len() != 1 || uses[l.0 as usize] != defs[i] + 1 {
            continue;
        }
        t[i] = match targets[0] {
            (0, f) => Some((l, *otherwise, f)),
            (1, tb) => Some((l, tb, *otherwise)),
            _ => None,
        };
    }
    t
}

/// Locals whose own memory is referenced: a `Ref` or `Subslice` of a
/// place that doesn't go through a pointer.
fn addressed(cx: &Cx, body: &Body) -> Vec<bool> {
    let mut a = vec![false; body.locals.len()];
    for b in &body.blocks {
        // a drop with glue passes the place's address (a field of a
        // local: its address, whatever the local's type)
        if let TermKind::Drop { place: q, .. } = &b.term.kind {
            let l = q.local.0 as usize;
            let glue = !q.proj.is_empty() || body.locals.get(l).is_some_and(|d| cx.tcx.drop_glue_of(d.ty).is_some());
            if glue && !q.proj.contains(&Proj::Deref) {
                a[l] = true;
            }
        }
        for s in &b.stmts {
            // (a fake borrow takes no address)
            if let StmtKind::Assign(_, rv @ (Rvalue::Ref(_, q) | Rvalue::Subslice(_, q, ..))) = &s.kind {
                if !matches!(rv, Rvalue::Ref(BorrowKind::Fake, _)) && !q.proj.contains(&Proj::Deref) {
                    a[q.local.0 as usize] = true;
                }
            }
        }
    }
    a
}

/// The leaves in [lo, hi), at offsets from lo.
fn window(ls: &[Leaf], lo: u32, hi: u32) -> Lv {
    ls.iter()
        .filter(|lf| lf.off >= lo && lf.off < hi)
        .map(|&lf| Leaf { off: lf.off - lo, ..lf })
        .collect()
}

/// Whether block `b` is only `unreachable`.
fn unreachable_blk(body: &Body, b: Bb) -> bool {
    body.blocks.get(b.0 as usize).is_some_and(|x| x.stmts.is_empty() && matches!(x.term.kind, TermKind::Unreachable))
}

/// The order to emit the blocks in: chains from block 0, each block
/// followed by the successor it ends with a branch to (a goto's, a
/// call's, a switch's otherwise, or its last target when otherwise is
/// unreachable), when that isn't placed yet, so the branch costs
/// nothing; the rest in IR order. Per block, the block after it.
fn block_order(body: &Body) -> (Vec<usize>, Vec<usize>) {
    let n = body.blocks.len();
    let mut placed = vec![false; n];
    let mut order = Vec::with_capacity(n);
    for start in 0..n {
        let mut b = start;
        while !placed[b] {
            placed[b] = true;
            order.push(b);
            let next = match &body.blocks[b].term.kind {
                TermKind::Goto(t) | TermKind::FalseEdge { real: t, .. } | TermKind::Drop { target: t, .. } | TermKind::Assert { target: t, .. } => *t,
                TermKind::Call { target: Some(t), .. } => *t,
                TermKind::SwitchInt { targets, otherwise, .. } => match targets.last() {
                    Some(&(_, t)) if unreachable_blk(body, *otherwise) => t,
                    _ => *otherwise,
                },
                _ => break,
            };
            b = next.0 as usize;
            if b >= n {
                break;
            }
        }
    }
    let mut after = vec![usize::MAX; n];
    for w in order.windows(2) {
        after[w[0]] = w[1];
    }
    (order, after)
}

/// Where a call goes: an IR callee, or a vtable slot (the vtable's
/// register, the slot's byte offset).
enum Tgt<'a> {
    Callee(&'a Callee),
    #[cfg_attr(not(test), allow(dead_code))]
    Slot(V, u32),
}

/// A vtable's first method slot, after `{drop, size, align}` (plan 3.4).
const VT_METHODS: u32 = 12;

/// A struct, enum, tuple or array: its words may hold padding.
fn is_agg(cx: &Cx, t: TyId) -> bool {
    matches!(cx.tcx.kind(t), TyKind::Adt(..) | TyKind::Tuple(_) | TyKind::Array(..) | TyKind::Closure(..))
}

/// Select instructions for one body.
pub fn select(cx: &mut Cx, body: &Body) -> R<Func> {
    // the forwarding rewrites and the hoisted constants, as overlays on
    // the body (it is not copied): the use counts are what they would
    // be after both
    let mut uses = use_counts(body);
    let nb = body.blocks.len();
    let mut fwd = alloc::vec![false; nb];
    let mut fdest: Vec<Option<Place>> = alloc::vec![None; nb];
    let mut skip = alloc::vec![false; nb];
    for (i, f) in forward_plan(body, &uses).into_iter().enumerate() {
        if let Some(f) = f {
            // t loses its definition and the read in B's first statement
            uses[f.t.0 as usize] -= 2;
            fwd[i] = true;
            skip[f.target] = true;
            fdest[i] = Some(f.z);
        }
    }
    let mut ltys: Vec<TyId> = body.locals.iter().map(|d| d.ty).collect();
    let mut konst: Vec<Option<Const>> = alloc::vec![None; ltys.len()];
    let mut hoist = Vec::new();
    for (c, n) in hoist_plan(cx, body) {
        hoist.push((c.clone(), ltys.len()));
        ltys.push(c.ty);
        konst.push(Some(c));
        uses.push(n);
    }
    let thread = thread_plan(cx, body, &uses);
    let mut el = elided(cx, body, &uses, &fwd)?;
    el.resize(ltys.len(), false);
    let ret_ty = body.locals.first().ok_or_else(|| err("a body without a return place"))?.ty;
    let params: Vec<TyId> = (1..=body.arg_count).map(|i| body.locals[i as usize].ty).collect();
    let abi = cx.abi(&params, ret_ty, false);
    let ret_ind = abi.ret == Ret::Indirect;
    let mut addr = addressed(cx, body);
    addr.resize(ltys.len(), false);
    let mut s = Sel {
        cx,
        body,
        f: Func::new(body.file),
        homes: Vec::new(),
        labs: Vec::new(),
        after: Vec::new(),
        ret: Lab(0),
        cold: Vec::new(),
        ovf_ix: Vec::new(),
        uses,
        fwd,
        elided: el,
        ltys,
        fdest,
        skip,
        hoist,
        thread,
        ztest: zero_tested(body),
        facts: Facts::new(body),
    };
    for i in 0..s.ltys.len() {
        let ty = s.ltys[i];
        if s.elided[i] {
            s.homes.push(None);
            continue;
        }
        if i == 0 && ret_ind {
            let p = s.f.v();
            s.homes.push(Some(Home::Mem(Base::R(p))));
            continue;
        }
        let mut ls = Vec::new();
        if !addr[i] && s.flat(ty, 0, &mut ls)? {
            let leaves = ls
                .into_iter()
                .map(|(off, l)| {
                    let w0 = s.f.v();
                    let w1 = if l.size > 4 { s.f.v() } else { w0 };
                    Leaf { off, l: Ll::of(&l), w: [w0, w1] }
                })
                .collect();
            s.homes.push(Some(Home::Regs(leaves)));
            continue;
        }
        // an argument wholly on the stack stays where the caller put it
        if i >= 1 && i <= body.arg_count as usize {
            let locs = &abi.args[i - 1];
            if let Some(&WLoc::Stack(so)) = locs.first() {
                if locs.iter().enumerate().all(|(k, w)| *w == WLoc::Stack(so + 4 * k as u32)) {
                    s.homes.push(Some(Home::Mem(Base::In(so / 4))));
                    continue;
                }
            }
        }
        let l = s.l(ty);
        let slot = s.f.slot(l.size, l.align);
        s.homes.push(Some(Home::Mem(Base::Slot(slot))));
    }
    s.labs = (0..body.blocks.len()).map(|_| s.f.lab()).collect();
    s.ret = s.f.lab();
    if ret_ind {
        if let Some(Home::Mem(Base::R(p))) = s.homes[0].clone() {
            s.f.push(I::Copy { rd: p, rs: V(0) });
        }
    }
    // arguments; a scalar's words go straight to its registers
    for (i, locs) in abi.args.iter().enumerate() {
        let Some(home) = s.homes[i + 1].clone() else { continue };
        let home = match home {
            Home::Regs(h) => h,
            Home::Mem(Base::In(_)) => continue,
            Home::Mem(b) => {
                // split between registers and the stack: the register
                // words, then the stack ones (as a block when many)
                let l = s.l(body.locals[i + 1].ty);
                let nst = locs.iter().filter(|w| matches!(w, WLoc::Stack(_))).count();
                // (memcpy takes any alignment, and the stack's words are
                // the value's bytes in order)
                let block = nst > 8;
                let mut words = Vec::new();
                let mut first = None;
                for (w, loc) in locs.iter().enumerate() {
                    words.push(match *loc {
                        WLoc::Reg(r) => V(r as u32),
                        WLoc::Stack(so) if block => {
                            first = Some((w as u32, so));
                            break;
                        }
                        WLoc::Stack(so) => {
                            let t = s.f.v();
                            s.f.push(I::Ld { m: Mem::W, rt: t, base: Base::In(so / 4), off: 0 });
                            t
                        }
                    });
                }
                s.store_words(b, 0, l.size, l.align, &words);
                if let Some((w0, so0)) = first {
                    let d = s.addr(b, 4 * w0 as i32);
                    let src = s.addr(Base::In(so0 / 4), 0);
                    let c = s.f.v();
                    s.f.push(I::Imm { rd: c, v: l.size - 4 * w0 });
                    s.rt_call("memcpy", &[d, src, c], 0);
                }
                continue;
            }
        };
        let padded = is_agg(s.cx, body.locals[i + 1].ty);
        if let [lf] = &home[..] {
            // a scalar, or an aggregate with one word-sized leaf
            if lf.off == 0 && lf.words() == locs.len() && (lf.l.size >= 4 || !padded) {
                for (k, loc) in locs.iter().enumerate() {
                    match *loc {
                        WLoc::Reg(r) => s.f.push(I::Copy { rd: lf.w[k], rs: V(r as u32) }),
                        WLoc::Stack(so) => s.f.push(I::Ld { m: Mem::W, rt: lf.w[k], base: Base::In(so / 4), off: 0 }),
                    }
                }
                continue;
            }
        }
        let mut words = Vec::new();
        for loc in locs {
            words.push(match *loc {
                WLoc::Reg(r) => V(r as u32),
                WLoc::Stack(so) => {
                    let t = s.f.v();
                    s.f.push(I::Ld { m: Mem::W, rt: t, base: Base::In(so / 4), off: 0 });
                    t
                }
            });
        }
        s.unpack(&words, &home, padded);
    }
    // constant addresses used more than once, defined at entry
    for (i, k) in konst.iter().enumerate() {
        let Some(c) = k else { continue };
        let Some(Some(Home::Regs(home))) = s.homes.get(i) else { continue };
        let Some(d) = home.first().map(|lf| lf.w[0]) else { continue };
        let v = s.konst_raw(c)?;
        if let Some(src) = v.first() {
            s.f.push(I::Copy { rd: d, rs: src.w[0] });
        }
    }
    let (order, after) = block_order(body);
    s.after = after;
    for i in order {
        let l = s.labs[i];
        s.f.push(I::Bind(l));
        s.block(i)?;
    }
    // the return
    s.f.push(I::Bind(s.ret));
    if ret_ind {
        if let Some(Home::Mem(Base::R(p))) = s.homes[0].clone() {
            s.f.push(I::Copy { rd: V(0), rs: p });
        }
        s.f.push(I::Ret { n: 1 });
    } else {
        let n = match abi.ret {
            Ret::Regs(n) => n as usize,
            _ => 0,
        };
        if n > 0 {
            let words: Vec<Option<V>> = match s.homes[0].clone().ok_or_else(|| err("a dead return place"))? {
                Home::Regs(h) => s.pack(&h, n),
                Home::Mem(b) => {
                    let l = s.l(ret_ty);
                    (0..n as u32).map(|w| Some(s.mem_word(b, 0, l.size, l.align, w))).collect()
                }
            };
            for (k, w) in words.iter().enumerate() {
                match w {
                    Some(v) => s.f.push(I::Copy { rd: V(k as u32), rs: *v }),
                    None => s.f.push(I::Imm { rd: V(k as u32), v: 0 }),
                }
            }
        }
        s.f.push(I::Ret { n: n as u8 });
    }
    s.cold_blocks()?;
    Ok(s.f)
}

fn scalar_mem(size: u32, signed: bool) -> Mem {
    match (size, signed) {
        (1, false) => Mem::B,
        (1, true) => Mem::Sb,
        (2, false) => Mem::H,
        (2, true) => Mem::Sh,
        _ => Mem::W,
    }
}

fn ext_for(size: u32, signed: bool) -> Option<Ext> {
    match (size, signed) {
        (1, true) => Some(Ext::Sxtb),
        (1, false) => Some(Ext::Uxtb),
        (2, true) => Some(Ext::Sxth),
        (2, false) => Some(Ext::Uxth),
        _ => None,
    }
}

fn lsl(v: V, n: u8) -> B2 {
    B2::Sh(v, Shift { kind: ShiftKind::Lsl, amt: n })
}

impl<'a, 't> Sel<'a, 't> {
    fn l(&mut self, t: TyId) -> L {
        self.cx.l(t)
    }

    fn op_ty(&mut self, op: &Operand) -> R<TyId> {
        op_ty(self.cx, self.body, op)
    }

    fn place_ty(&mut self, p: &Place) -> R<TyId> {
        place_ty(self.cx, self.body, p)
    }

    fn v(&mut self) -> V {
        self.f.v()
    }

    fn push(&mut self, i: I) {
        self.f.push(i);
    }

    /// The scalar leaves of t at `base`: false when t is not flat.
    fn flat(&mut self, t: TyId, base: u32, out: &mut Vec<(u32, L)>) -> R<bool> {
        let l = self.l(t);
        match l.class {
            Class::Zst => Ok(true),
            Class::Int { .. } | Class::Pair => {
                out.push((base, l));
                Ok(true)
            }
            Class::Unsized => Ok(false),
            Class::Mem => {
                if l.elem.is_some() {
                    return Ok(false);
                }
                if let Some((ts, signed)) = l.tag {
                    return self.flat_enum(t, base, ts, signed, l.size, out);
                }
                // an enum in a niche: its dataful variant's fields
                let var = self.cx.enc(t).map(|e| e.dataful);
                let n = match self.cx.tcx.kind(t).clone() {
                    TyKind::Tuple(ts) => ts.len(),
                    // an environment, as the tuple of its upvars
                    TyKind::Closure(c, _) => self.cx.tcx.closures[c.0 as usize].upvars.len(),
                    TyKind::Adt(a, _) => {
                        let d = self.cx.tcx.adt(a);
                        // (an enum in a niche: up to 8 bytes, as a tagged one;
                        // G176: a union's fields overlap, in memory)
                        if d.variants.len() != 1 && (var.is_none() || l.size > 8) || d.kind == crate::ty::AdtKind::Union {
                            return Ok(false);
                        }
                        d.variants[var.unwrap_or(0) as usize].fields.len()
                    }
                    _ => return Ok(false),
                };
                for k in 0..n as u32 {
                    let ft = self.cx.field_ty(t, var, k)?;
                    let fo = self.cx.field_off(t, var, k)?;
                    if !self.flat(ft, base + fo, out)? {
                        return Ok(false);
                    }
                }
                Ok(out.len() <= 16)
            }
        }
    }

    /// An enum of up to two words, flat: its tag (a leaf at 0) and the
    /// union of its variants' leaves (the tag first, then in variant
    /// order). Leaves at one offset must agree (they are one leaf), and
    /// others may not overlap. A field's leaves
    /// are those in its range (place windows), so a field with padding,
    /// where another variant's leaf could sit, keeps the enum in memory.
    #[inline(never)]
    fn flat_enum(&mut self, t: TyId, base: u32, ts: u8, signed: bool, size: u32, out: &mut Vec<(u32, L)>) -> R<bool> {
        let TyKind::Adt(a, _) = *self.cx.tcx.kind(t) else { return Ok(false) };
        if size > 8 {
            return Ok(false);
        }
        let tl = L { size: ts as u32, align: ts as u32, class: Class::Int { size: ts, signed }, float: None, tag: None, elem: None };
        let mut ls = alloc::vec![(0, tl)];
        let nv = self.cx.tcx.adt(a).variants.len() as u32;
        for v in 0..nv {
            for k in 0..self.cx.tcx.adt(a).variants[v as usize].fields.len() as u32 {
                let ft = self.cx.field_ty(t, Some(v), k)?;
                let fo = self.cx.field_off(t, Some(v), k)?;
                let n = ls.len();
                if !self.flat(ft, fo, &mut ls)? || ls[n..].iter().map(|x| x.1.size).sum::<u32>() != self.l(ft).size {
                    return Ok(false);
                }
            }
        }
        let n = out.len();
        'next: for x in ls {
            for y in &out[n..] {
                if y.0 == base + x.0 && y.1.size == x.1.size && y.1.class == x.1.class {
                    continue 'next;
                }
                if base + x.0 < y.0 + y.1.size && y.0 < base + x.0 + x.1.size {
                    return Ok(false);
                }
            }
            out.push((base + x.0, x.1));
        }
        Ok(out.len() <= 16)
    }

    /// The tag of an enum in registers, for variant `v`; with `done`
    /// (the leaves an aggregate wrote), 0 in every other leaf, so that each
    /// has a value.
    fn set_discr_regs(&mut self, ls: &[Leaf], t: TyId, v: u32, done: Option<&[u32]>) -> R<()> {
        let w = self.cx.tag_write(t, v)?;
        for lf in ls {
            let tag = w.filter(|w| w.0 == lf.off);
            for k in 0..lf.words() {
                let v = match tag {
                    Some(w) if k == 0 => w.2,
                    _ if done.is_some_and(|x| !x.contains(&lf.off)) => 0,
                    _ => continue,
                };
                self.push(I::Imm { rd: lf.w[k], v });
            }
        }
        Ok(())
    }

    fn leaf(l: L, w0: V, w1: V) -> Val {
        Lv::one(Leaf { off: 0, l: Ll::of(&l), w: [w0, w1] })
    }

    // ------------------------------------------------------------------
    // words

    /// Unpack words (the layout's) into the leaves' registers. `padded`:
    /// the words are an aggregate's, whose padding is anyone's (AAPCS
    /// leaves it unspecified, and a value copied in from memory brings
    /// whatever its padding bytes held): a narrow leaf is extended even
    /// alone in its word. A scalar's words come extended already.
    fn unpack(&mut self, words: &[V], leaves: &[Leaf], padded: bool) {
        for (i, lf) in leaves.iter().enumerate() {
            let k = (lf.off / 4) as usize;
            let Some(&w) = words.get(k) else { continue };
            if lf.words() == 2 {
                self.push(I::Copy { rd: lf.w[0], rs: w });
                if let Some(&w1) = words.get(k + 1) {
                    self.push(I::Copy { rd: lf.w[1], rs: w1 });
                }
                continue;
            }
            let size = lf.l.size;
            let s = 8 * (lf.off % 4);
            let alone = !leaves.iter().enumerate().any(|(j, o)| j != i && o.off / 4 == lf.off / 4);
            let signed = lf.l.signed();
            if size == 4 || (alone && s == 0 && !padded) {
                self.push(I::Copy { rd: lf.w[0], rs: w });
            } else if s + 8 * size == 32 {
                let k = if signed { ShiftKind::Asr } else { ShiftKind::Lsr };
                self.push(I::Shift { k, s: false, rd: lf.w[0], rm: w, n: s as u8 });
            } else {
                let mut src = w;
                if s > 0 {
                    let t = self.v();
                    self.push(I::Shift { k: ShiftKind::Lsr, s: false, rd: t, rm: w, n: s as u8 });
                    src = t;
                }
                let e = ext_for(size, signed).unwrap_or(Ext::Uxtb);
                self.push(I::Ext { op: e, rd: lf.w[0], rm: src });
            }
        }
    }

    /// The words of a value (`n` of them); None for a word that is all
    /// padding.
    fn pack(&mut self, leaves: &[Leaf], n: usize) -> Vec<Option<V>> {
        let mut words: Vec<Option<V>> = vec![None; n];
        for k in 0..n {
            let mut acc: Option<V> = None;
            let mut first = true;
            let here: Vec<Leaf> = leaves.iter().copied().filter(|lf| (lf.off / 4) as usize == k).collect();
            if let Some(lf) = leaves.iter().find(|lf| lf.words() == 2 && (lf.off / 4) as usize + 1 == k) {
                words[k] = Some(lf.w[1]);
                continue;
            }
            let alone = here.len() == 1;
            for lf in &here {
                if lf.words() == 2 {
                    acc = Some(lf.w[0]);
                    break;
                }
                let s = 8 * (lf.off % 4);
                let size = lf.l.size;
                let mut v = lf.w[0];
                if size == 4 || (alone && s == 0) {
                    acc = Some(v);
                    break;
                }
                // narrow: clear what lies above it unless shifted out
                if lf.l.signed() && s + 8 * size < 32 {
                    let t = self.v();
                    self.push(I::Ext { op: ext_for(size, false).unwrap_or(Ext::Uxtb), rd: t, rm: v });
                    v = t;
                }
                let t = self.v();
                if first {
                    if s == 0 {
                        self.push(I::Copy { rd: t, rs: v });
                    } else {
                        self.push(I::Shift { k: ShiftKind::Lsl, s: false, rd: t, rm: v, n: s as u8 });
                    }
                } else {
                    let a = acc.unwrap();
                    let b = if s == 0 { B2::R(v) } else { lsl(v, s as u8) };
                    self.push(I::Dp { op: Dp::Orr, s: false, rd: t, rn: a, b });
                }
                acc = Some(t);
                first = false;
            }
            words[k] = acc;
        }
        words
    }

    // ------------------------------------------------------------------
    // places and operands

    /// A hoisted constant's pseudo-local.
    fn hoisted(&self, c: &Const) -> Option<usize> {
        if !hoistable(c) {
            return None;
        }
        self.hoist.iter().find(|(k, _)| k == c).map(|&(_, l)| l)
    }

    /// An operand that is a constant (not a hoisted one: that is a
    /// pseudo-local's value).
    fn is_konst(&self, op: &Operand) -> bool {
        matches!(op, Operand::Const(c) if self.hoisted(c).is_none())
    }

    fn konst(&mut self, c: &Const) -> R<Val> {
        if let Some(l) = self.hoisted(c) {
            if let Some(Home::Regs(h)) = &self.homes[l] {
                return Ok(h.clone());
            }
        }
        self.konst_raw(c)
    }

    fn konst_raw(&mut self, c: &Const) -> R<Val> {
        let l = self.l(c.ty);
        if l.zst() {
            return Ok(Lv::new());
        }
        match &c.kind {
            ConstKind::Zst => Ok(Lv::new()),
            ConstKind::Vtable(..) => Err(err("a generic constant reached codegen")),
            ConstKind::Int(v) | ConstKind::Float(v) => {
                let mut lo = *v as u32;
                if let Class::Int { size, signed: true } = l.class {
                    if size < 4 {
                        let sh = 32 - 8 * size as u32;
                        lo = (((lo << sh) as i32) >> sh) as u32;
                    }
                }
                let w0 = self.v();
                self.push(I::Imm { rd: w0, v: lo });
                let mut w1 = w0;
                if l.size > 4 {
                    w1 = self.v();
                    self.push(I::Imm { rd: w1, v: (*v >> 32) as u32 });
                }
                Ok(Self::leaf(l, w0, w1))
            }
            ConstKind::Str(d) => {
                let len = match self.cx.tcx.data.get(d.0 as usize) {
                    Some(DataDef::Bytes(b)) => b.len() as u32,
                    _ => return Err(err("Str constant: data not bytes")),
                };
                let s = self.cx.data_sym(*d)?;
                let (w0, w1) = (self.v(), self.v());
                self.push(I::Addr { rd: w0, a: AddrK::Sym(s, 0) });
                self.push(I::Imm { rd: w1, v: len });
                Ok(Self::leaf(l, w0, w1))
            }
            ConstKind::DataAddr(d) => {
                let s = self.cx.data_sym(*d)?;
                let w0 = self.v();
                self.push(I::Addr { rd: w0, a: AddrK::Sym(s, 0) });
                Ok(Self::leaf(l, w0, w0))
            }
            ConstKind::FnAddr(f) => {
                let s = self.cx.fn_sym(*f)?;
                let w0 = self.v();
                self.push(I::Addr { rd: w0, a: AddrK::Sym(s, 0) });
                Ok(Self::leaf(l, w0, w0))
            }
            ConstKind::GenericFnAddr(..) => Err(err("generic fn address in codegen")),
        }
    }

    fn operand(&mut self, op: &Operand) -> R<Val> {
        match op {
            Operand::Const(c) => self.konst(c),
            Operand::Copy(p) | Operand::Move(p) => self.read(p),
        }
    }

    /// An operand for moving: aggregates in memory stay there.
    fn operand_v(&mut self, op: &Operand) -> R<Value> {
        match op {
            Operand::Const(c) => Ok(Value::Flat(self.konst(c)?)),
            Operand::Copy(p) | Operand::Move(p) => match self.place(p)? {
                Pl::Regs(ls) => Ok(Value::Flat(ls)),
                Pl::Mem { base, off, ty, .. } => {
                    let l = self.l(ty);
                    if l.zst() {
                        Ok(Value::Flat(Lv::new()))
                    } else if l.in_regs() {
                        Ok(Value::Flat(self.load(base, off, ty)?))
                    } else {
                        Ok(Value::Mem { base, off, ty })
                    }
                }
            },
        }
    }

    /// A 32-bit operand's register.
    fn reg(&mut self, op: &Operand) -> R<V> {
        let v = self.operand(op)?;
        v.first().map(|l| l.w[0]).ok_or_else(|| err("lir: scalar operand, no value"))
    }

    /// An operand's two words (for a one-word value, the second is the
    /// first).
    fn reg2(&mut self, op: &Operand) -> R<(V, V)> {
        let v = self.operand(op)?;
        let l = v.first().ok_or_else(|| err("lir: scalar operand, no value"))?;
        Ok((l.w[0], l.w[1]))
    }

    /// An integer constant that fits 32 bits, normalized.
    fn imm_of(&mut self, op: &Operand) -> Option<u32> {
        if let Operand::Const(c) = op {
            if let ConstKind::Int(v) = c.kind {
                let l = self.l(c.ty);
                if l.size <= 4 && !l.zst() {
                    let mut lo = v as u32;
                    if let Class::Int { size, signed: true } = l.class {
                        if size < 4 {
                            let sh = 32 - 8 * size as u32;
                            lo = (((lo << sh) as i32) >> sh) as u32;
                        }
                    }
                    return Some(lo);
                }
            }
        }
        None
    }

    /// The second operand of a data-processing op: an immediate when it
    /// encodes.
    fn b2(&mut self, op: Dp, s: bool, b: &Operand) -> R<B2> {
        if let Some(v) = self.imm_of(b) {
            if enc::dp_imm_ok(op, if s { Flags::Set } else { Flags::Keep }, v) {
                return Ok(B2::Imm(v));
            }
        }
        Ok(B2::R(self.reg(b)?))
    }

    /// `v` as an immediate (an add's, sub's or cmp's) when it is a byte,
    /// else in a register.
    fn imm8(&mut self, v: u32) -> B2 {
        if v < 256 {
            return B2::Imm(v);
        }
        let r = self.v();
        self.push(I::Imm { rd: r, v });
        B2::R(r)
    }

    fn cmp_b2(&mut self, b: &Operand) -> R<B2> {
        if let Some(v) = self.imm_of(b) {
            if enc::test_imm_ok(Test::Cmp, v) {
                return Ok(B2::Imm(v));
            }
        }
        Ok(B2::R(self.reg(b)?))
    }

    /// base+off with off and off+span both reachable by a load or store
    /// (a register base moves; the frame's bases are the encoder's).
    fn reach(&mut self, base: Base, off: i32, span: u32) -> (Base, i32) {
        match base {
            Base::R(b) if !(enc::off_ok(off) && enc::off_ok(off + span as i32)) => {
                let t = self.v();
                self.push(I::Lea { rd: t, base: Base::R(b), off });
                (Base::R(t), 0)
            }
            _ => (base, off),
        }
    }

    /// The address base+off in a register (not to be written).
    fn addr(&mut self, base: Base, off: i32) -> V {
        if let (Base::R(v), 0) = (base, off) {
            return v;
        }
        let t = self.v();
        self.push(I::Lea { rd: t, base, off });
        t
    }

    fn place(&mut self, p: &Place) -> R<Pl> {
        let i = p.local.0 as usize;
        let mut ty = *self.ltys.get(i).ok_or_else(|| err("local out of range"))?;
        let mut var = None;
        // leading fields and downcasts of a local in registers narrow its
        // leaves as they are copied out of its home
        let mut k0 = 0;
        let mut st = match self.homes.get(i) {
            Some(Some(Home::Regs(_))) => {
                let (mut lo, mut hi) = (0u32, u32::MAX);
                while let Some(pr) = p.proj.get(k0) {
                    match *pr {
                        Proj::Field(n) => {
                            let fo = self.cx.field_off(ty, var, n)?;
                            let ft = self.cx.field_ty(ty, var, n)?;
                            let fs = self.cx.l(ft).size;
                            lo += fo;
                            hi = lo + fs;
                            ty = ft;
                            var = None;
                        }
                        Proj::Downcast(d) => var = Some(d),
                        _ => break,
                    }
                    k0 += 1;
                }
                let Some(Some(Home::Regs(ls))) = self.homes.get(i) else { unreachable!() };
                if k0 == 0 {
                    Pl::Regs(ls.clone())
                } else {
                    Pl::Regs(window(&ls, lo, hi))
                }
            }
            Some(Some(Home::Mem(b))) => Pl::Mem { base: *b, off: 0, ty, v: None },
            _ => return Err(err("lir: a read of an elided local")),
        };
        // the length of the slice behind the last deref, for a
        // ConstIndex from the end
        let mut fat: Option<V> = None;
        for (k, pr) in p.proj.iter().enumerate().skip(k0) {
            let next_from_end = matches!(p.proj.get(k + 1), Some(Proj::ConstIndex { from_end: true, .. }));
            st = match (st, *pr) {
                (Pl::Regs(ls), Proj::Field(n)) => {
                    let fo = self.cx.field_off(ty, var, n)?;
                    let ft = self.cx.field_ty(ty, var, n)?;
                    let fs = self.l(ft).size;
                    ty = ft;
                    var = None;
                    Pl::Regs(window(&ls, fo, fo + fs))
                }
                (Pl::Regs(ls), Proj::Downcast(d)) => {
                    var = Some(d);
                    Pl::Regs(ls)
                }
                (Pl::Regs(ls), Proj::Deref) => {
                    let lf = ls.first().ok_or_else(|| err("lir: a deref of a value without one"))?;
                    let b = lf.w[0];
                    fat = if lf.words() == 2 { Some(lf.w[1]) } else { None };
                    ty = pointee(self.cx, ty)?;
                    var = None;
                    Pl::Mem { base: Base::R(b), off: 0, ty, v: None }
                }
                (Pl::Regs(_), Proj::Index(_) | Proj::ConstIndex { .. } | Proj::Subslice { .. }) => {
                    return Err(unsup("an index into a register value"))
                }
                (Pl::Mem { base, off, .. }, Proj::Subslice { from, to, from_end }) => {
                    // no bounds check; a slice's length is slice_parts'
                    let e = elem_ty(self.cx, ty)?;
                    let es = self.l(e).size;
                    if !from_end {
                        ty = self.cx.tcx.intern(TyKind::Array(e, to.wrapping_sub(from)));
                    }
                    var = None;
                    fat = None;
                    Pl::Mem { base, off: off + (from * es) as i32, ty, v: None }
                }
                (Pl::Mem { base, off, .. }, Proj::ConstIndex { offset, from_end, .. }) => {
                    // the match has checked the length: no bounds check
                    let e = elem_ty(self.cx, ty)?;
                    let es = self.l(e).size;
                    let n = match self.cx.tcx.kind(ty) {
                        TyKind::Array(_, n) => Some(*n),
                        _ => None,
                    };
                    ty = e;
                    var = None;
                    match (from_end, n) {
                        (false, _) => Pl::Mem { base, off: off + (offset * es) as i32, ty, v: None },
                        (true, Some(n)) => Pl::Mem { base, off: off + (n.wrapping_sub(offset) * es) as i32, ty, v: None },
                        (true, None) => {
                            let len = fat.take().ok_or_else(|| err("ConstIndex from end: no slice len"))?;
                            let b = self.addr(base, off);
                            let ix = self.v();
                            let o = if enc::dp_imm_ok(Dp::Sub, Flags::Keep, offset) {
                                B2::Imm(offset)
                            } else {
                                let c = self.v();
                                self.push(I::Imm { rd: c, v: offset });
                                B2::R(c)
                            };
                            self.push(I::Dp { op: Dp::Sub, s: false, rd: ix, rn: len, b: o });
                            let nb = if es == 0 {
                                b
                            } else if is_pow2(es) {
                                let t = self.v();
                                let k = es.trailing_zeros() as u8;
                                let sh = if k == 0 { B2::R(ix) } else { lsl(ix, k) };
                                self.push(I::Dp { op: Dp::Add, s: false, rd: t, rn: b, b: sh });
                                t
                            } else {
                                let c = self.v();
                                self.push(I::Imm { rd: c, v: es });
                                let t = self.v();
                                self.push(I::Mla { rd: t, rn: ix, rm: c, ra: b });
                                t
                            };
                            Pl::Mem { base: Base::R(nb), off: 0, ty, v: None }
                        }
                    }
                }
                (Pl::Mem { base, off, .. }, Proj::Field(n)) => {
                    let fo = self.cx.field_off(ty, var, n)? as i32;
                    ty = self.cx.field_ty(ty, var, n)?;
                    var = None;
                    Pl::Mem { base, off: off + fo, ty, v: None }
                }
                (Pl::Mem { base, off, ty: t, .. }, Proj::Downcast(d)) => {
                    var = Some(d);
                    Pl::Mem { base, off, ty: t, v: Some(d) }
                }
                (Pl::Mem { base, off, .. }, Proj::Deref) => {
                    let (b, o) = self.reach(base, off, 8);
                    if next_from_end {
                        let l = self.v();
                        self.push(I::Ld { m: Mem::W, rt: l, base: b, off: o + 4 });
                        fat = Some(l);
                    }
                    let t = self.v();
                    self.push(I::Ld { m: Mem::W, rt: t, base: b, off: o });
                    ty = pointee(self.cx, ty)?;
                    var = None;
                    Pl::Mem { base: Base::R(t), off: 0, ty, v: None }
                }
                (Pl::Mem { base, off, .. }, Proj::Index(ix)) => {
                    let e = elem_ty(self.cx, ty)?;
                    let es = self.l(e).size;
                    let iv = match self.homes[ix.0 as usize].clone() {
                        Some(Home::Regs(ls)) => ls.first().map(|l| l.w[0]).ok_or_else(|| err("lir: an index local without a value"))?,
                        Some(Home::Mem(b)) => {
                            let t = self.v();
                            self.push(I::Ld { m: Mem::W, rt: t, base: b, off: 0 });
                            t
                        }
                        None => return Err(err("lir: an index local without a value")),
                    };
                    let b = self.addr(base, off);
                    let nb = if es == 0 {
                        b
                    } else if is_pow2(es) {
                        let t = self.v();
                        let k = es.trailing_zeros() as u8;
                        let sh = if k == 0 { B2::R(iv) } else { lsl(iv, k) };
                        self.push(I::Dp { op: Dp::Add, s: false, rd: t, rn: b, b: sh });
                        t
                    } else {
                        let c = self.v();
                        self.push(I::Imm { rd: c, v: es });
                        let t = self.v();
                        self.push(I::Mla { rd: t, rn: iv, rm: c, ra: b });
                        t
                    };
                    ty = e;
                    var = None;
                    Pl::Mem { base: Base::R(nb), off: 0, ty, v: None }
                }
            };
        }
        Ok(match st {
            Pl::Mem { base, off, v, .. } => Pl::Mem { base, off, ty, v },
            r => r,
        })
    }

    /// The register of a place that is one scalar word of a local,
    /// without emitting anything.
    fn reg_dest(&mut self, p: &Place) -> Option<V> {
        let Home::Regs(home) = self.homes.get(p.local.0 as usize)?.as_ref()? else { return None };
        let mut ty = self.ltys[p.local.0 as usize];
        let mut lo = 0u32;
        let mut var = None;
        for pr in &p.proj {
            match *pr {
                Proj::Field(n) => {
                    lo += self.cx.field_off(ty, var, n).ok()?;
                    ty = self.cx.field_ty(ty, var, n).ok()?;
                    var = None;
                }
                Proj::Downcast(d) => var = Some(d),
                _ => return None,
            }
        }
        let l = self.cx.l(ty);
        if l.size > 4 || !matches!(l.class, Class::Int { .. }) {
            return None;
        }
        home.iter().find(|lf| lf.off == lo && lf.l.size == l.size).map(|lf| lf.w[0])
    }

    fn reg_dest2(&mut self, p: &Place) -> Option<(V, V)> {
        if !p.proj.is_empty() {
            return None;
        }
        let Home::Regs(home) = self.homes.get(p.local.0 as usize)?.as_ref()? else { return None };
        match &home[..] {
            [lf] if lf.words() == 2 => Some((lf.w[0], lf.w[1])),
            _ => None,
        }
    }

    fn load(&mut self, base: Base, off: i32, ty: TyId) -> R<Val> {
        let mut ls = Vec::new();
        if !self.flat(ty, 0, &mut ls)? {
            return Err(unsup("a load of a value that is not flat"));
        }
        let size = self.l(ty).size;
        let (b, o) = self.reach(base, off, size);
        let mut out = Lv::new();
        for (lo, l) in ls {
            let w0 = self.v();
            let mut w1 = w0;
            match l.class {
                Class::Int { size, signed } if size <= 4 => {
                    self.push(I::Ld { m: scalar_mem(size as u32, signed), rt: w0, base: b, off: o + lo as i32 });
                }
                _ => {
                    w1 = self.v();
                    self.push(I::Ld { m: Mem::W, rt: w0, base: b, off: o + lo as i32 });
                    self.push(I::Ld { m: Mem::W, rt: w1, base: b, off: o + lo as i32 + 4 });
                }
            }
            out.push(Leaf { off: lo, l: Ll::of(&l), w: [w0, w1] });
        }
        Ok(out)
    }

    fn store(&mut self, base: Base, off: i32, size: u32, val: &[Leaf]) {
        let (b, o) = self.reach(base, off, size);
        for lf in val {
            let at = o + lf.off as i32;
            match lf.l.class {
                Class::Int { size, .. } if size <= 4 => {
                    self.push(I::St { m: scalar_mem(size as u32, false), rt: lf.w[0], base: b, off: at });
                }
                _ => {
                    self.push(I::St { m: Mem::W, rt: lf.w[0], base: b, off: at });
                    self.push(I::St { m: Mem::W, rt: lf.w[1], base: b, off: at + 4 });
                }
            }
        }
    }

    fn read(&mut self, p: &Place) -> R<Val> {
        match self.place(p)? {
            Pl::Regs(ls) => Ok(ls),
            Pl::Mem { base, off, ty, .. } => self.load(base, off, ty),
        }
    }

    fn write(&mut self, p: &Place, val: &[Leaf]) -> R<()> {
        if self.homes[p.local.0 as usize].is_none() && !p.proj.contains(&Proj::Deref) {
            return Ok(());
        }
        match self.place(p)? {
            Pl::Regs(ls) => {
                if ls.len() != val.len() {
                    return Err(err("lir: a value of another shape"));
                }
                for (d, s) in ls.iter().zip(val) {
                    for k in 0..d.words() {
                        if d.w[k] != s.w[k] {
                            self.push(I::Copy { rd: d.w[k], rs: s.w[k] });
                        }
                    }
                }
            }
            Pl::Mem { base, off, ty, .. } => {
                let size = self.l(ty).size;
                self.store(base, off, size, val);
            }
        }
        Ok(())
    }

    fn write_v(&mut self, p: &Place, v: Value) -> R<()> {
        match v {
            Value::Flat(val) => self.write(p, &val),
            Value::Mem { base, off, ty } => {
                if self.homes[p.local.0 as usize].is_none() && !p.proj.contains(&Proj::Deref) {
                    return Ok(());
                }
                match self.place(p)? {
                    Pl::Regs(_) => {
                        let val = self.load(base, off, ty)?;
                        self.write(p, &val)
                    }
                    Pl::Mem { base: d, off: o, .. } => {
                        let l = self.l(ty);
                        self.copy_mem((d, o), (base, off), l.size, l.align);
                        Ok(())
                    }
                }
            }
        }
    }

    /// Word w of a size-byte object at base+off (with align < 4, put
    /// together from halfwords or bytes, zero past the end).
    fn mem_word(&mut self, base: Base, off: i32, size: u32, align: u32, w: u32) -> V {
        let n = (size - (4 * w).min(size)).min(4);
        let (b, o) = self.reach(base, off + 4 * w as i32, 4);
        let rd = self.v();
        if align >= 4 || n == 0 {
            self.push(I::Ld { m: Mem::W, rt: rd, base: b, off: o });
            return rd;
        }
        let step = if align >= 2 && n % 2 == 0 { 2 } else { 1 };
        let m = if step == 2 { Mem::H } else { Mem::B };
        self.push(I::Ld { m, rt: rd, base: b, off: o });
        let mut acc = rd;
        let mut k = step;
        while k < n {
            let t = self.v();
            self.push(I::Ld { m, rt: t, base: b, off: o + k as i32 });
            let a = self.v();
            self.push(I::Dp { op: Dp::Orr, s: false, rd: a, rn: acc, b: lsl(t, (8 * k) as u8) });
            acc = a;
            k += step;
        }
        acc
    }

    /// Store words into a size-byte object at base+off.
    fn store_words(&mut self, base: Base, off: i32, size: u32, align: u32, words: &[V]) {
        for (w, &v) in words.iter().enumerate() {
            let w = w as u32;
            if 4 * w >= size {
                break;
            }
            let n = (size - 4 * w).min(4);
            let (b, o) = self.reach(base, off + 4 * w as i32, 4);
            if align >= 4 && n == 4 {
                self.push(I::St { m: Mem::W, rt: v, base: b, off: o });
                continue;
            }
            let step = if align >= 2 && n % 2 == 0 { 2 } else { 1 };
            let m = if step == 2 { Mem::H } else { Mem::B };
            self.push(I::St { m, rt: v, base: b, off: o });
            let mut k = step;
            while k < n {
                let t = self.v();
                self.push(I::Shift { k: ShiftKind::Lsr, s: false, rd: t, rm: v, n: (8 * k) as u8 });
                self.push(I::St { m, rt: t, base: b, off: o + k as i32 });
                k += step;
            }
        }
    }

    /// Copy size bytes from s to d (not overlapping, or the same).
    fn copy_mem(&mut self, d: (Base, i32), s: (Base, i32), size: u32, align: u32) {
        if size == 0 {
            return;
        }
        if size > INLINE_COPY {
            let a = self.addr(d.0, d.1);
            let b = self.addr(s.0, s.1);
            let c = self.v();
            self.push(I::Imm { rd: c, v: size });
            self.rt_call("memcpy", &[a, b, c], 0);
            return;
        }
        let (step, m) = if align >= 4 {
            (4, Mem::W)
        } else if align >= 2 {
            (2, Mem::H)
        } else {
            (1, Mem::B)
        };
        if step == 4 && size >= 12 {
            // ldm/stm of up to four words at a time, through two address
            // registers that move along. The words' registers serve only
            // the copy and are never spilled: each ldm and its stm agree
            // on them, so the encoder can list them in its order.
            let sa = self.v();
            self.push(I::Lea { rd: sa, base: s.0, off: s.1 });
            let da = self.v();
            self.push(I::Lea { rd: da, base: d.0, off: d.1 });
            let f = &mut self.f;
            let rs = [f.v(), f.v(), f.v(), f.v()];
            f.tiny.resize(f.nv as usize, false);
            f.tiny[f.nv as usize - 4..].fill(true);
            let mut left = size / 4;
            while left > 0 {
                let n = left.min(4);
                left -= n;
                // the last single word needs no move: ldr/str [rn]
                let wb = left > 0 || n > 1;
                self.push(I::Ldstm { load: true, rn: sa, rs, n: n as u8, wb });
                self.push(I::Ldstm { load: false, rn: da, rs, n: n as u8, wb });
            }
            return;
        }
        let (db, doff) = self.reach(d.0, d.1, size);
        let (sb, soff) = self.reach(s.0, s.1, size);
        let mut k = 0;
        while k < size {
            let t = self.v();
            self.push(I::Ld { m, rt: t, base: sb, off: soff + k as i32 });
            self.push(I::St { m, rt: t, base: db, off: doff + k as i32 });
            k += step;
        }
    }

    /// Write a scalar result.
    fn put(&mut self, p: &Place, l: L, w0: V, w1: V) -> R<()> {
        self.write(p, &Self::leaf(l, w0, w1))
    }

    /// The register to compute a 32-bit result for p in.
    fn dst(&mut self, p: &Place) -> V {
        match self.reg_dest(p) {
            Some(v) => v,
            None => self.v(),
        }
    }

    fn norm(&mut self, r: V, t: TyId) {
        if matches!(self.cx.tcx.kind(t), TyKind::Bool) {
            return;
        }
        let l = self.l(t);
        if let Class::Int { size, signed } = l.class {
            if let Some(e) = ext_for(size as u32, signed) {
                self.push(I::Ext { op: e, rd: r, rm: r });
            }
        }
    }

    // ------------------------------------------------------------------
    // statements

    fn stmt(&mut self, s: &Stmt) -> R<()> {
        match &s.kind {
            StmtKind::Assign(p, rv) => self.assign(p, rv),
            StmtKind::SetDiscriminant(p, v) => match self.place(p)? {
                Pl::Mem { base, off, ty, .. } => self.set_discr(base, off, ty, *v),
                Pl::Regs(ls) => {
                    let t = self.place_ty(p)?;
                    self.set_discr_regs(&ls, t, *v, None)
                }
            },
            StmtKind::StorageLive(_) | StmtKind::StorageDead(_) | StmtKind::FakeRead(_) | StmtKind::Ascribe(..) | StmtKind::AscribeCall { .. } | StmtKind::AscribePlace(..) | StmtKind::Nop => Ok(()),
        }
    }

    fn set_discr(&mut self, base: Base, off: i32, t: TyId, v: u32) -> R<()> {
        if let Some((at, n, x)) = self.cx.tag_write(t, v)? {
            let r = self.v();
            self.push(I::Imm { rd: r, v: x });
            let (b, o) = self.reach(base, off + at as i32, 4);
            self.push(I::St { m: scalar_mem(n, false), rt: r, base: b, off: o });
        }
        Ok(())
    }

    fn assign(&mut self, p: &Place, rv: &Rvalue) -> R<()> {
        let dt = self.place_ty(p)?;
        let dl = self.l(dt);
        if dl.zst() {
            return Ok(());
        }
        if self.homes[p.local.0 as usize].is_none() && !p.proj.contains(&Proj::Deref) {
            return Ok(());
        }
        match rv {
            Rvalue::NullaryOp(op, t) => {
                let v = self.cx.null_op(*op, *t)?;
                let rd = self.dst(p);
                self.push(I::Imm { rd, v });
                self.put(p, dl, rd, rd)
            }
            Rvalue::Use(op) => {
                let v = self.operand_v(op)?;
                self.write_v(p, v)
            }
            Rvalue::BinOp(op, a, b) => self.binop(p, dl, *op, a, b),
            Rvalue::CheckedBinOp(op, a, b) => {
                let r = self.checked(*op, a, b, Ovf::Flag)?;
                let mut q = p.clone();
                q.proj.push(Proj::Field(0));
                let rt = self.place_ty(&q)?;
                let rl = self.l(rt);
                self.put(&q, rl, r.lo, r.hi)?;
                let mut q = p.clone();
                q.proj.push(Proj::Field(1));
                let bt = self.place_ty(&q)?;
                let bl = self.l(bt);
                let fl = r.flag.ok_or_else(|| err("lir: a checked op without its flag"))?;
                self.put(&q, bl, fl, fl)
            }
            Rvalue::UnOp(op, a) => self.unop(p, dl, *op, a),
            Rvalue::Cast(k, a, to) => self.cast(p, *k, a, *to),
            // a borrow for borrowck only: its temp is read by FakeRead alone
            Rvalue::Ref(BorrowKind::Fake, _) => Ok(()),
            Rvalue::Ref(_, q) => {
                let v = self.ref_of(q, dl)?;
                self.write(p, &v)
            }
            Rvalue::Len(q) => {
                let r = self.len(q)?;
                self.put(p, dl, r, r)
            }
            Rvalue::Discriminant(q) => {
                let zero = p.proj.is_empty() && self.uses[p.local.0 as usize] == 2 && self.ztest[p.local.0 as usize];
                let rd = self.discriminant(q, zero)?;
                if dl.size > 4 {
                    let hi = self.v();
                    self.push(I::Shift { k: ShiftKind::Asr, s: false, rd: hi, rm: rd, n: 31 });
                    return self.put(p, dl, rd, hi);
                }
                self.put(p, dl, rd, rd)
            }
            Rvalue::Subslice(_, q, a, b) => {
                let qt = self.place_ty(q)?;
                let e = elem_ty(self.cx, qt)?;
                let es = self.l(e).size;
                let (base, off) = match self.place(q)? {
                    Pl::Mem { base, off, .. } => (base, off),
                    Pl::Regs(_) => return Err(unsup("a subslice of a register value")),
                };
                let s = self.reg(a)?;
                let en = self.reg(b)?;
                let pb = self.addr(base, off);
                let ptr = self.v();
                self.scaled_add(ptr, pb, s, es);
                let len = self.v();
                self.push(I::Dp { op: Dp::Sub, s: false, rd: len, rn: en, b: B2::R(s) });
                self.put(p, dl, ptr, len)
            }
            Rvalue::Aggregate(k, ops) => self.aggregate(p, dt, k, ops),
            Rvalue::Repeat(op, n) => self.repeat(p, dl, op, *n),
        }
    }

    /// rd = pb + s * es (an element offset: a shift for a power of two).
    fn scaled_add(&mut self, rd: V, pb: V, s: V, es: u32) {
        if es == 0 {
            self.push(I::Copy { rd, rs: pb });
        } else if is_pow2(es) {
            let k = es.trailing_zeros() as u8;
            let sh = if k == 0 { B2::R(s) } else { lsl(s, k) };
            self.push(I::Dp { op: Dp::Add, s: false, rd, rn: pb, b: sh });
        } else {
            let c = self.v();
            self.push(I::Imm { rd: c, v: es });
            self.push(I::Mla { rd, rn: s, rm: c, ra: pb });
        }
    }

    /// p = a.add(b): a raw pointer plus a count of its pointee.
    fn offset(&mut self, p: &Place, dl: L, a: &Operand, b: &Operand) -> R<()> {
        let t = self.op_ty(a)?;
        let e = pointee(self.cx, t)?;
        let es = self.l(e).size;
        let pa = self.reg(a)?;
        let rd = self.dst(p);
        match self.imm_of(b) {
            Some(n) => {
                let c = n.wrapping_mul(es);
                if c == 0 {
                    self.push(I::Copy { rd, rs: pa });
                } else if enc::dp_imm_ok(Dp::Add, Flags::Keep, c) {
                    self.push(I::Dp { op: Dp::Add, s: false, rd, rn: pa, b: B2::Imm(c) });
                } else if enc::dp_imm_ok(Dp::Sub, Flags::Keep, c.wrapping_neg()) {
                    self.push(I::Dp { op: Dp::Sub, s: false, rd, rn: pa, b: B2::Imm(c.wrapping_neg()) });
                } else {
                    let k = self.v();
                    self.push(I::Imm { rd: k, v: c });
                    self.push(I::Dp { op: Dp::Add, s: false, rd, rn: pa, b: B2::R(k) });
                }
            }
            None => {
                let n = self.reg(b)?;
                self.scaled_add(rd, pa, n, es);
            }
        }
        self.put(p, dl, rd, rd)
    }

    fn ref_of(&mut self, q: &Place, dl: L) -> R<Val> {
        let qt = self.place_ty(q)?;
        if self.l(qt).class == Class::Unsized {
            let (p, n) = self.slice_parts(q)?;
            return Ok(Self::leaf(dl, p, n));
        }
        match self.place(q)? {
            Pl::Mem { base, off, .. } => {
                let r = self.addr(base, off);
                Ok(Self::leaf(dl, r, r))
            }
            Pl::Regs(_) => Err(unsup("a reference to a register local")),
        }
    }

    /// The pointer and length of an unsized place: `*fat`, or a slice
    /// `Subslice` of one.
    fn slice_parts(&mut self, q: &Place) -> R<(V, V)> {
        match q.proj.split_last() {
            Some((Proj::Deref, pre)) => {
                let pre = Place { local: q.local, proj: pre.to_vec() };
                self.reg2(&Operand::Copy(pre))
            }
            Some((&Proj::Subslice { from, to, from_end: true }, pre)) => {
                let pre = Place { local: q.local, proj: pre.to_vec() };
                let (p, n) = self.slice_parts(&pre)?;
                let pt = self.place_ty(&pre)?;
                let e = elem_ty(self.cx, pt)?;
                let es = self.l(e).size;
                let np = self.addr(Base::R(p), (from * es) as i32);
                let d = from + to;
                if d == 0 {
                    return Ok((np, n));
                }
                let b = if enc::dp_imm_ok(Dp::Sub, Flags::Keep, d) {
                    B2::Imm(d)
                } else {
                    let c = self.v();
                    self.push(I::Imm { rd: c, v: d });
                    B2::R(c)
                };
                let nn = self.v();
                self.push(I::Dp { op: Dp::Sub, s: false, rd: nn, rn: n, b });
                Ok((np, nn))
            }
            // G234: the unsized last field of an unsized struct
            Some((&Proj::Field(f), pre)) => {
                let pre = Place { local: q.local, proj: pre.to_vec() };
                let (p, n) = self.slice_parts(&pre)?;
                let pt = self.place_ty(&pre)?;
                let off = self.cx.field_off(pt, None, f)?;
                Ok((self.addr(Base::R(p), off as i32), n))
            }
            _ => Err(err("unsized place: not a deref or subslice")),
        }
    }

    fn len(&mut self, q: &Place) -> R<V> {
        let qt = self.place_ty(q)?;
        if let TyKind::Array(_, n) = self.cx.tcx.kind(qt) {
            let n = *n;
            let r = self.v();
            self.push(I::Imm { rd: r, v: n });
            return Ok(r);
        }
        if let Some((Proj::Subslice { .. } | Proj::Field(_), _)) = q.proj.split_last() {
            return Ok(self.slice_parts(q)?.1);
        }
        let Some((Proj::Deref, pre)) = q.proj.split_last() else {
            return Err(err("Len: not an array or slice deref"));
        };
        let pre = Place { local: q.local, proj: pre.to_vec() };
        let v = self.read(&pre)?;
        v.first().map(|l| l.w[1]).ok_or_else(|| err("lir: Len of a valueless pointer"))
    }

    /// `zero`: the result is only tested for 0 ([`zero_tested`]).
    fn discriminant(&mut self, q: &Place, zero: bool) -> R<V> {
        let qt = self.place_ty(q)?;
        let l = self.l(qt);
        let enc = self.cx.enc(qt);
        // the tag, or the niche (G57): its offset, size and sign
        let at = match (l.tag, enc) {
            (Some((ts, signed)), _) => Some((0, ts as u32, signed)),
            (None, Some(e)) => Some((e.at.off, e.at.size as u32, false)),
            _ => None,
        };
        let x = self.v();
        match (at, self.place(q)?) {
            (Some((o, n, signed)), Pl::Mem { base, off, .. }) => {
                let (b, o) = self.reach(base, off + o as i32, 4);
                self.push(I::Ld { m: scalar_mem(n, signed), rt: x, base: b, off: o });
            }
            (Some((o, n, signed)), Pl::Regs(ls)) => {
                let lf = ls.iter().find(|lf| lf.off == o).ok_or_else(|| err("lir: an enum in registers without its tag"))?;
                // as the load from memory reads it: a sub-word tag or niche may
                // sit sign-extended in its register (a negative discriminant)
                match ext_for(n, signed) {
                    Some(op) => self.push(I::Ext { op, rd: x, rm: lf.w[0] }),
                    None => self.push(I::Copy { rd: x, rs: lf.w[0] }),
                }
            }
            (None, _) => {
                let d = match self.cx.tcx.kind(qt) {
                    TyKind::Adt(a, _) => self.cx.tcx.adt(*a).variants.first().map_or(0, |v| v.discr),
                    _ => return Err(err("Discriminant of a non-enum")),
                };
                self.push(I::Imm { rd: x, v: d as u32 });
            }
        }
        let Some(e) = enc else { return Ok(x) };
        // rel = x - start; rd = rel < count ? first + rel : dataful
        if e.at.start != 0 {
            let b = self.imm8(e.at.start);
            self.push(I::Dp { op: Dp::Sub, s: false, rd: x, rn: x, b });
        }
        if zero && e.first == 0 && e.at.count == 1 {
            // only tested for 0: rel is 0 for variant 0 alone
            return Ok(x);
        }
        let (rd, skip) = (self.v(), self.f.lab());
        self.push(I::Imm { rd, v: e.dataful });
        let b = self.imm8(e.at.count);
        self.push(I::Test { op: Test::Cmp, rn: x, b });
        self.push(I::Bc(Cond::Hs, skip));
        self.push(I::Dp { op: Dp::Add, s: false, rd, rn: x, b: B2::Imm(e.first) });
        self.push(I::Bind(skip));
        Ok(rd)
    }

    fn aggregate(&mut self, p: &Place, dt: TyId, k: &AggKind, ops: &[Operand]) -> R<()> {
        if let AggKind::FatPtr(_) = k {
            let [d, n] = ops else { return Err(err("fat pointer not from [data, len]")) };
            let d = self.reg(d)?;
            let n = self.reg(n)?;
            let dl = self.l(dt);
            return self.put(p, dl, d, n);
        }
        if self.const_agg(p, k, ops)? {
            return Ok(());
        }
        let var = match k {
            AggKind::Adt(_, v, _) => Some(*v),
            _ => None,
        };
        let mut fields = Vec::new();
        for (i, op) in ops.iter().enumerate() {
            let (fo, ft) = match k {
                AggKind::Array(e) => {
                    let es = self.l(*e).size;
                    (es * i as u32, *e)
                }
                _ => (self.cx.field_off(dt, var, i as u32)?, self.cx.field_ty(dt, var, i as u32)?),
            };
            // constants are made where they are stored (keeping them all
            // live at once would spill them); other operands are read
            // first, in case one reads the destination
            let v = if self.is_konst(op) { None } else { Some(self.operand_v(op)?) };
            let fs = self.l(ft).size;
            fields.push((fo, fs, v, op));
        }
        match self.place(p)? {
            Pl::Regs(ls) => {
                if matches!(k, AggKind::Array(_)) {
                    return Err(unsup("an array in registers"));
                }
                let mut done = Vec::new();
                for (fo, _, v, op) in fields {
                    let v = match v {
                        None => self.operand(op)?,
                        Some(Value::Flat(v)) => v,
                        Some(Value::Mem { base, off, ty }) => self.load(base, off, ty)?,
                    };
                    let v = match Value::Flat(v) {
                        Value::Flat(v) => v,
                        Value::Mem { base, off, ty } => self.load(base, off, ty)?,
                    };
                    for s in v.iter() {
                        let d = ls.iter().find(|d| d.off == fo + s.off).ok_or_else(|| err("lir: aggregate field shape"))?;
                        done.push(d.off);
                        for w in 0..d.words() {
                            if d.w[w] != s.w[w] {
                                self.push(I::Copy { rd: d.w[w], rs: s.w[w] });
                            }
                        }
                    }
                }
                if let Some(v) = var {
                    self.set_discr_regs(&ls, dt, v, Some(&done))?;
                }
            }
            Pl::Mem { base, off, ty, .. } => {
                for (fo, fs, v, op) in fields {
                    let v = match v {
                        Some(v) => v,
                        None => self.operand_v(op)?,
                    };
                    match v {
                        Value::Flat(v) => self.store(base, off + fo as i32, fs, &v),
                        Value::Mem { base: sb, off: so, ty: st } => {
                            let l = self.l(st);
                            self.copy_mem((base, off + fo as i32), (sb, so), l.size, l.align);
                        }
                    }
                }
                if let Some(v) = var {
                    self.set_discr(base, off, ty, v)?;
                }
            }
        }
        Ok(())
    }

    /// An array of constants over INLINE_COPY bytes (a const's value at a
    /// use, a literal): its bytes once in .rodata ([`Cx::blob`]), copied
    /// in, where storing element by element is ~8 bytes of code a word.
    /// Whether it was one.
    ///
    /// Still a copy per use (and a frame local for it): sema gives each
    /// use of a const array its value as an Aggregate into a fresh local.
    /// rustc's MIR instead refers to the const's one allocation, which a
    /// read like `C[i]` indexes in place; the IR could do the same with a
    /// promoted static (a `DataDef` the place derefs), leaving this for
    /// literals only.
    #[inline(never)]
    fn const_agg(&mut self, p: &Place, k: &AggKind, ops: &[Operand]) -> R<bool> {
        let AggKind::Array(e) = k else { return Ok(false) };
        let size = match self.l(*e).class {
            Class::Int { size, .. } => size as usize,
            _ => return Ok(false),
        };
        if size * ops.len() <= INLINE_COPY as usize {
            return Ok(false);
        }
        let mut b = Vec::with_capacity(size * ops.len());
        for op in ops {
            let Operand::Const(Const { kind: ConstKind::Int(v) | ConstKind::Float(v), .. }) = op else { return Ok(false) };
            for k in 0..size {
                b.push((v >> (8 * k)) as u8);
            }
        }
        let Pl::Mem { base, off, .. } = self.place(p)? else { return Err(unsup("an array in registers")) };
        let s = self.cx.blob(&b);
        let a = self.v();
        self.push(I::Addr { rd: a, a: AddrK::Sym(s, 0) });
        self.copy_mem((base, off), (Base::R(a), 0), b.len() as u32, 4);
        Ok(true)
    }

    fn repeat(&mut self, p: &Place, dl: L, op: &Operand, n: u32) -> R<()> {
        let Some((e, es)) = dl.elem else {
            return Err(err("Repeat into a non-array"));
        };
        let el = self.l(e);
        if n == 0 || el.zst() {
            return Ok(());
        }
        let v = self.operand_v(op)?;
        let (base, off) = match self.place(p)? {
            Pl::Mem { base, off, .. } => (base, off),
            Pl::Regs(_) => return Err(unsup("an array in registers")),
        };
        match v {
            Value::Flat(val) if n <= 8 => {
                for i in 0..n {
                    self.store(base, off + (i * es) as i32, es, &val);
                }
            }
            Value::Flat(val) => {
                // q runs from the first element to the end
                let q = self.v();
                self.push(I::Lea { rd: q, base, off });
                let end = self.v();
                self.push(I::Lea { rd: end, base: Base::R(q), off: (n * es) as i32 });
                let step = if enc::dp_imm_ok(Dp::Add, Flags::Keep, es) {
                    B2::Imm(es)
                } else {
                    let c = self.v();
                    self.push(I::Imm { rd: c, v: es });
                    B2::R(c)
                };
                let top = self.f.lab();
                self.push(I::Bind(top));
                self.store(Base::R(q), 0, es, &val);
                self.push(I::Dp { op: Dp::Add, s: false, rd: q, rn: q, b: step });
                self.push(I::Test { op: Test::Cmp, rn: q, b: B2::R(end) });
                self.push(I::Bc(Cond::Lo, top));
            }
            Value::Mem { base: sb, off: so, .. } => {
                // the first element, then doubling copies
                self.copy_mem((base, off), (sb, so), es, el.align);
                let mut k = 1;
                while k < n {
                    let cnt = k.min(n - k);
                    self.copy_mem((base, off + (k * es) as i32), (base, off), cnt * es, el.align);
                    k *= 2;
                }
            }
        }
        Ok(())
    }

    // ------------------------------------------------------------------
    // arithmetic

    fn rt_call(&mut self, name: &'static str, args: &[V], nret: u32) -> Vec<V> {
        for (k, &a) in args.iter().enumerate() {
            self.push(I::Copy { rd: V(k as u32), rs: a });
        }
        let mask = ((1u32 << args.len()) - 1) as u8;
        self.push(I::Call { to: To::Ext(name), uses: mask, noret: false });
        (0..nret)
            .map(|k| {
                let t = self.v();
                self.push(I::Copy { rd: t, rs: V(k) });
                t
            })
            .collect()
    }

    fn compare(&mut self, op: BinOp, a: &Operand, b: &Operand) -> R<CmpRes> {
        let t = self.op_ty(a)?;
        let l = self.l(t);
        if let Some(f) = l.float {
            return self.fcompare(op, a, b, f).map(CmpRes::Val);
        }
        let s = l.signed();
        let c = |sg: Cond, un: Cond| if s { sg } else { un };
        if l.size <= 4 {
            let ra = self.reg(a)?;
            let b2 = self.cmp_b2(b)?;
            // `t = x & m` just made, then t == 0 or t != 0: `ands` (Z is
            // the result's)
            match self.f.code.last_mut() {
                Some(I::Dp { op: Dp::And, s, rd, .. }) if *rd == ra && matches!(b2, B2::Imm(0)) && matches!(op, BinOp::Eq | BinOp::Ne) => *s = true,
                _ => self.push(I::Test { op: Test::Cmp, rn: ra, b: b2 }),
            }
            return Ok(CmpRes::Cond(match op {
                BinOp::Eq => Cond::Eq,
                BinOp::Ne => Cond::Ne,
                BinOp::Lt => c(Cond::Lt, Cond::Lo),
                BinOp::Le => c(Cond::Le, Cond::Ls),
                BinOp::Gt => c(Cond::Gt, Cond::Hi),
                _ => c(Cond::Ge, Cond::Hs),
            }));
        }
        let (a0, a1) = self.reg2(a)?;
        let (b0, b1) = self.reg2(b)?;
        Ok(CmpRes::Cond(match op {
            BinOp::Eq | BinOp::Ne => {
                self.push(I::Cmp64Eq { a0, a1, b0, b1 });
                if op == BinOp::Eq {
                    Cond::Eq
                } else {
                    Cond::Ne
                }
            }
            BinOp::Lt | BinOp::Ge => {
                let t = self.v();
                self.push(I::Test { op: Test::Cmp, rn: a0, b: B2::R(b0) });
                self.push(I::Dp { op: Dp::Sbc, s: true, rd: t, rn: a1, b: B2::R(b1) });
                if op == BinOp::Lt {
                    c(Cond::Lt, Cond::Lo)
                } else {
                    c(Cond::Ge, Cond::Hs)
                }
            }
            _ => {
                let t = self.v();
                self.push(I::Test { op: Test::Cmp, rn: b0, b: B2::R(a0) });
                self.push(I::Dp { op: Dp::Sbc, s: true, rd: t, rn: b1, b: B2::R(a1) });
                if op == BinOp::Gt {
                    c(Cond::Lt, Cond::Lo)
                } else {
                    c(Cond::Ge, Cond::Hs)
                }
            }
        }))
    }

    fn fcompare(&mut self, op: BinOp, a: &Operand, b: &Operand, f: FloatTy) -> R<V> {
        let d = f == FloatTy::F64;
        let (a0, a1) = self.reg2(a)?;
        let (b0, b1) = self.reg2(b)?;
        let name = match (op, d) {
            (BinOp::Eq | BinOp::Ne, false) => "__aeabi_fcmpeq",
            (BinOp::Lt, false) => "__aeabi_fcmplt",
            (BinOp::Le, false) => "__aeabi_fcmple",
            (BinOp::Gt, false) => "__aeabi_fcmpgt",
            (BinOp::Ge, false) => "__aeabi_fcmpge",
            (BinOp::Eq | BinOp::Ne, true) => "__aeabi_dcmpeq",
            (BinOp::Lt, true) => "__aeabi_dcmplt",
            (BinOp::Le, true) => "__aeabi_dcmple",
            (BinOp::Gt, true) => "__aeabi_dcmpgt",
            (BinOp::Ge, true) => "__aeabi_dcmpge",
            _ => return Err(err("a float comparison that isn't one")),
        };
        let r = if d { self.rt_call(name, &[a0, a1, b0, b1], 1) } else { self.rt_call(name, &[a0, b0], 1) };
        if op == BinOp::Ne {
            let t = self.v();
            self.push(I::Dp { op: Dp::Eor, s: false, rd: t, rn: r[0], b: B2::Imm(1) });
            return Ok(t);
        }
        Ok(r[0])
    }

    fn binop(&mut self, p: &Place, dl: L, op: BinOp, a: &Operand, b: &Operand) -> R<()> {
        if is_cmp(op) {
            match self.compare(op, a, b)? {
                CmpRes::Cond(c) => {
                    let rd = self.dst(p);
                    self.push(I::SetCond { rd, c });
                    return self.put(p, dl, rd, rd);
                }
                CmpRes::Val(v) => return self.put(p, dl, v, v),
            }
        }
        if op == BinOp::Offset {
            return self.offset(p, dl, a, b);
        }
        let t = self.op_ty(a)?;
        let l = self.l(t);
        if let Some(f) = l.float {
            let d = f == FloatTy::F64;
            let (a0, a1) = self.reg2(a)?;
            let (b0, b1) = self.reg2(b)?;
            let name = match (op, d) {
                (BinOp::Add, false) => "__aeabi_fadd",
                (BinOp::Sub, false) => "__aeabi_fsub",
                (BinOp::Mul, false) => "__aeabi_fmul",
                (BinOp::Div, false) => "__aeabi_fdiv",
                (BinOp::Rem, false) => "fmodf",
                (BinOp::Add, true) => "__aeabi_dadd",
                (BinOp::Sub, true) => "__aeabi_dsub",
                (BinOp::Mul, true) => "__aeabi_dmul",
                (BinOp::Div, true) => "__aeabi_ddiv",
                (BinOp::Rem, true) => "fmod",
                _ => return Err(err("float op floats lack")),
            };
            if d {
                let r = self.rt_call(name, &[a0, a1, b0, b1], 2);
                return self.put(p, dl, r[0], r[1]);
            }
            let r = self.rt_call(name, &[a0, b0], 1);
            return self.put(p, dl, r[0], r[0]);
        }
        let s = l.signed();
        if l.size > 4 {
            let (lo, hi) = self.binop64(p, op, a, b, s)?;
            return self.put(p, dl, lo, hi);
        }
        let bits = l.size * 8;
        let rd = self.dst(p);
        let mut norm = false;
        let zt = op == BinOp::Rem && p.proj.is_empty() && self.uses[p.local.0 as usize] == 2 && self.ztest[p.local.0 as usize];
        match op {
            BinOp::Add | BinOp::Sub | BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor => {
                let mut dop = match op {
                    BinOp::Add => Dp::Add,
                    BinOp::Sub => Dp::Sub,
                    BinOp::BitAnd => Dp::And,
                    BinOp::BitOr => Dp::Orr,
                    _ => Dp::Eor,
                };
                let (mut x, mut y) = (a, b);
                if self.imm_of(a).is_some() && self.imm_of(b).is_none() {
                    if op == BinOp::Sub {
                        dop = Dp::Rsb;
                    }
                    (x, y) = (b, a);
                }
                let ra = self.reg(x)?;
                let b2 = self.b2(dop, false, y)?;
                self.push(I::Dp { op: dop, s: false, rd, rn: ra, b: b2 });
                norm = matches!(op, BinOp::Add | BinOp::Sub);
            }
            BinOp::Mul => {
                let ra = self.reg(a)?;
                let rb = self.reg(b)?;
                self.push(I::Mul { rd, rn: ra, rm: rb });
                norm = true;
            }
            // signed, by 2^k (k >= 1, 2^k positive): an arithmetic shift of
            // x biased by 2^k - 1 when negative (rounding toward zero), and
            // x less that shifted back; a remainder only tested for zero is
            // a mask (x is a multiple of 2^k either way)
            BinOp::Div | BinOp::Rem if s && !zt && self.imm_of(b).is_some_and(|n| n > 1 && is_pow2(n) && n >> (bits - 1) == 0) => {
                let k = self.imm_of(b).unwrap_or(2).trailing_zeros() as u8;
                let ra = self.reg(a)?;
                let sign = if k == 1 {
                    ra
                } else {
                    let m = self.v();
                    self.push(I::Shift { k: ShiftKind::Asr, s: false, rd: m, rm: ra, n: 31 });
                    m
                };
                let t = self.v();
                self.push(I::Dp { op: Dp::Add, s: false, rd: t, rn: ra, b: B2::Sh(sign, Shift { kind: ShiftKind::Lsr, amt: 32 - k }) });
                if op == BinOp::Div {
                    self.push(I::Shift { k: ShiftKind::Asr, s: false, rd, rm: t, n: k });
                } else {
                    let q = self.v();
                    self.push(I::Shift { k: ShiftKind::Lsr, s: false, rd: q, rm: t, n: k });
                    self.push(I::Dp { op: Dp::Sub, s: false, rd, rn: ra, b: B2::Sh(q, Shift { kind: ShiftKind::Lsl, amt: k }) });
                }
            }
            // unsigned, by a power of two: a shift, a mask (and by 1, and a
            // signed remainder only tested for zero)
            BinOp::Div | BinOp::Rem if self.imm_of(b).is_some_and(|n| is_pow2(n) && (!s || zt || n == 1)) => {
                let n = self.imm_of(b).unwrap_or(1);
                let ra = self.reg(a)?;
                if op == BinOp::Div && n == 1 {
                    self.push(I::Copy { rd, rs: ra });
                } else if op == BinOp::Div {
                    self.push(I::Shift { k: ShiftKind::Lsr, s: false, rd, rm: ra, n: n.trailing_zeros() as u8 });
                } else if enc::dp_imm_ok(Dp::And, Flags::Keep, n - 1) {
                    self.push(I::Dp { op: Dp::And, s: false, rd, rn: ra, b: B2::Imm(n - 1) });
                } else {
                    let m = self.v();
                    self.push(I::Imm { rd: m, v: n - 1 });
                    self.push(I::Dp { op: Dp::And, s: false, rd, rn: ra, b: B2::R(m) });
                }
            }
            BinOp::Div | BinOp::Rem => {
                let ra = self.reg(a)?;
                let rb = self.reg(b)?;
                if op == BinOp::Div {
                    self.push(I::Div { s, rd, rn: ra, rm: rb });
                } else {
                    let q = self.v();
                    self.push(I::Div { s, rd: q, rn: ra, rm: rb });
                    self.push(I::Mls { rd, rn: q, rm: rb, ra });
                }
            }
            BinOp::Shl | BinOp::Shr => {
                let ra = self.reg(a)?;
                let k = match (op, s) {
                    (BinOp::Shl, _) => ShiftKind::Lsl,
                    (_, true) => ShiftKind::Asr,
                    _ => ShiftKind::Lsr,
                };
                match self.imm_of(b) {
                    Some(v) if v & (bits - 1) != 0 => {
                        self.push(I::Shift { k, s: false, rd, rm: ra, n: (v & (bits - 1)) as u8 });
                    }
                    Some(_) => self.push(I::Copy { rd, rs: ra }),
                    None => {
                        let (b0, _) = self.reg2(b)?;
                        let m = self.v();
                        self.push(I::Dp { op: Dp::And, s: false, rd: m, rn: b0, b: B2::Imm(bits - 1) });
                        self.push(I::ShiftReg { k, s: false, rd, rn: ra, rm: m });
                    }
                }
                norm = op == BinOp::Shl;
            }
            _ => return Err(err("lir: not a binary op")),
        }
        if norm {
            let t = self.op_ty(a)?;
            self.norm(rd, t);
        }
        self.put(p, dl, rd, rd)
    }

    /// (lo, hi) = a op b on 64 bits.
    fn binop64(&mut self, p: &Place, op: BinOp, a: &Operand, b: &Operand, s: bool) -> R<(V, V)> {
        let (a0, a1) = self.reg2(a)?;
        match op {
            BinOp::Shl | BinOp::Shr => {
                let k = match (op, s) {
                    (BinOp::Shl, _) => ShiftKind::Lsl,
                    (_, true) => ShiftKind::Asr,
                    _ => ShiftKind::Lsr,
                };
                if let Some(n) = self.imm_of(b) {
                    return Ok(self.shift64_const(k, a0, a1, n & 63));
                }
                let (b0, _) = self.reg2(b)?;
                let m = self.v();
                self.push(I::Dp { op: Dp::And, s: false, rd: m, rn: b0, b: B2::Imm(63) });
                let name = match k {
                    ShiftKind::Lsl => "__aeabi_llsl",
                    ShiftKind::Asr => "__aeabi_lasr",
                    _ => "__aeabi_llsr",
                };
                let r = self.rt_call(name, &[a0, a1, m], 2);
                return Ok((r[0], r[1]));
            }
            _ => {}
        }
        let (b0, b1) = self.reg2(b)?;
        let (lo, hi) = match (op, self.reg_dest2(p)) {
            (BinOp::Add | BinOp::Sub | BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor, Some(d)) => d,
            _ => (self.v(), self.v()),
        };
        match op {
            BinOp::Add | BinOp::Sub => {
                let (l, h) = if op == BinOp::Add { (Dp::Add, Dp::Adc) } else { (Dp::Sub, Dp::Sbc) };
                self.push(I::Dp { op: l, s: true, rd: lo, rn: a0, b: B2::R(b0) });
                self.push(I::Dp { op: h, s: false, rd: hi, rn: a1, b: B2::R(b1) });
            }
            BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor => {
                let d = match op {
                    BinOp::BitAnd => Dp::And,
                    BinOp::BitOr => Dp::Orr,
                    _ => Dp::Eor,
                };
                self.push(I::Dp { op: d, s: false, rd: lo, rn: a0, b: B2::R(b0) });
                self.push(I::Dp { op: d, s: false, rd: hi, rn: a1, b: B2::R(b1) });
            }
            BinOp::Mul => {
                self.push(I::Mull { op: Mull::Umull, lo, hi, rn: a0, rm: b0 });
                self.push(I::Mla { rd: hi, rn: a0, rm: b1, ra: hi });
                self.push(I::Mla { rd: hi, rn: a1, rm: b0, ra: hi });
            }
            BinOp::Div | BinOp::Rem => {
                let r = self.rt_call(if s { "__aeabi_ldivmod" } else { "__aeabi_uldivmod" }, &[a0, a1, b0, b1], 4);
                return Ok(if op == BinOp::Div { (r[0], r[1]) } else { (r[2], r[3]) });
            }
            _ => return Err(err("lir: not a binary op")),
        }
        Ok((lo, hi))
    }

    fn shift64_const(&mut self, k: ShiftKind, a0: V, a1: V, n: u32) -> (V, V) {
        let (lo, hi) = (self.v(), self.v());
        if n == 0 {
            self.push(I::Copy { rd: lo, rs: a0 });
            self.push(I::Copy { rd: hi, rs: a1 });
            return (lo, hi);
        }
        let sh = |v: V, kind: ShiftKind, amt: u32| B2::Sh(v, Shift { kind, amt: amt as u8 });
        match k {
            ShiftKind::Lsl if n < 32 => {
                let t = self.v();
                self.push(I::Shift { k: ShiftKind::Lsl, s: false, rd: t, rm: a1, n: n as u8 });
                self.push(I::Dp { op: Dp::Orr, s: false, rd: hi, rn: t, b: sh(a0, ShiftKind::Lsr, 32 - n) });
                self.push(I::Shift { k: ShiftKind::Lsl, s: false, rd: lo, rm: a0, n: n as u8 });
            }
            ShiftKind::Lsl => {
                if n == 32 {
                    self.push(I::Copy { rd: hi, rs: a0 });
                } else {
                    self.push(I::Shift { k: ShiftKind::Lsl, s: false, rd: hi, rm: a0, n: (n - 32) as u8 });
                }
                self.push(I::Imm { rd: lo, v: 0 });
            }
            _ if n < 32 => {
                let t = self.v();
                self.push(I::Shift { k: ShiftKind::Lsr, s: false, rd: t, rm: a0, n: n as u8 });
                self.push(I::Dp { op: Dp::Orr, s: false, rd: lo, rn: t, b: sh(a1, ShiftKind::Lsl, 32 - n) });
                self.push(I::Shift { k, s: false, rd: hi, rm: a1, n: n as u8 });
            }
            _ => {
                if n == 32 {
                    self.push(I::Copy { rd: lo, rs: a1 });
                } else {
                    self.push(I::Shift { k, s: false, rd: lo, rm: a1, n: (n - 32) as u8 });
                }
                if k == ShiftKind::Asr {
                    self.push(I::Shift { k: ShiftKind::Asr, s: false, rd: hi, rm: a1, n: 31 });
                } else {
                    self.push(I::Imm { rd: hi, v: 0 });
                }
            }
        }
        (lo, hi)
    }

    fn ovf_at(&mut self, c: Cond, ovf: Ovf) -> Option<V> {
        match ovf {
            Ovf::Branch(l) => {
                if l.0 != NEVER {
                    self.push(I::Bc(c, l));
                }
                None
            }
            Ovf::Flag => {
                let t = self.v();
                self.push(I::SetCond { rd: t, c });
                Some(t)
            }
        }
    }

    /// a op b with the overflow reported through `ovf`.
    fn checked(&mut self, op: BinOp, a: &Operand, b: &Operand, ovf: Ovf) -> R<Res> {
        let t = self.op_ty(a)?;
        let l = self.l(t);
        let s = l.signed();
        let size = l.size;
        match op {
            BinOp::Add | BinOp::Sub | BinOp::Mul if size <= 4 => {
                let wide = size == 4;
                let rd = self.v();
                if op == BinOp::Mul {
                    let ra = self.reg(a)?;
                    let rb = self.reg(b)?;
                    if wide {
                        let hi = self.v();
                        if s {
                            self.push(I::Mull { op: Mull::Smull, lo: rd, hi, rn: ra, rm: rb });
                            self.push(I::Test { op: Test::Cmp, rn: hi, b: B2::Sh(rd, Shift { kind: ShiftKind::Asr, amt: 31 }) });
                        } else {
                            self.push(I::Mull { op: Mull::Umull, lo: rd, hi, rn: ra, rm: rb });
                            self.push(I::Test { op: Test::Cmp, rn: hi, b: B2::Imm(0) });
                        }
                        let flag = self.ovf_at(Cond::Ne, ovf);
                        return Ok(Res { lo: rd, hi: rd, flag });
                    }
                    self.push(I::Mul { rd, rn: ra, rm: rb });
                } else {
                    let dop = if op == BinOp::Add { Dp::Add } else { Dp::Sub };
                    let ra = self.reg(a)?;
                    let b2 = self.b2(dop, wide, b)?;
                    self.push(I::Dp { op: dop, s: wide, rd, rn: ra, b: b2 });
                    if wide {
                        let c = match (op, s) {
                            (_, true) => Cond::Vs,
                            (BinOp::Add, false) => Cond::Hs,
                            _ => Cond::Lo,
                        };
                        let flag = self.ovf_at(c, ovf);
                        return Ok(Res { lo: rd, hi: rd, flag });
                    }
                }
                // 8 and 16 bits: computed in 32, then a range check
                let t = self.v();
                if s {
                    self.push(I::Ext { op: if size == 1 { Ext::Sxtb } else { Ext::Sxth }, rd: t, rm: rd });
                    self.push(I::Test { op: Test::Cmp, rn: t, b: B2::R(rd) });
                } else {
                    self.push(I::Shift { k: ShiftKind::Lsr, s: true, rd: t, rm: rd, n: (size * 8) as u8 });
                }
                let flag = self.ovf_at(Cond::Ne, ovf);
                Ok(Res { lo: rd, hi: rd, flag })
            }
            BinOp::Add | BinOp::Sub => {
                let (a0, a1) = self.reg2(a)?;
                let (b0, b1) = self.reg2(b)?;
                let (lo, hi) = (self.v(), self.v());
                let (dl, dh) = if op == BinOp::Add { (Dp::Add, Dp::Adc) } else { (Dp::Sub, Dp::Sbc) };
                self.push(I::Dp { op: dl, s: true, rd: lo, rn: a0, b: B2::R(b0) });
                self.push(I::Dp { op: dh, s: true, rd: hi, rn: a1, b: B2::R(b1) });
                let c = match (op, s) {
                    (_, true) => Cond::Vs,
                    (BinOp::Add, false) => Cond::Hs,
                    _ => Cond::Lo,
                };
                let flag = self.ovf_at(c, ovf);
                Ok(Res { lo, hi, flag })
            }
            BinOp::Mul => {
                let (a0, a1) = self.reg2(a)?;
                let (b0, b1) = self.reg2(b)?;
                // the wrapping product here, the overflow from rsrt
                let (lo, hi) = (self.v(), self.v());
                self.push(I::Mull { op: Mull::Umull, lo, hi, rn: a0, rm: b0 });
                self.push(I::Mla { rd: hi, rn: a0, rm: b1, ra: hi });
                self.push(I::Mla { rd: hi, rn: a1, rm: b0, ra: hi });
                let r = self.rt_call(if s { "rs_mulo_i64" } else { "rs_mulo_u64" }, &[a0, a1, b0, b1], 1);
                let flag = match ovf {
                    Ovf::Branch(l) => {
                        self.push(I::Cbz { nz: true, rn: r[0], l });
                        None
                    }
                    Ovf::Flag => Some(r[0]),
                };
                Ok(Res { lo, hi, flag })
            }
            BinOp::Shl | BinOp::Shr => {
                let bt = self.op_ty(b)?;
                let b64 = self.l(bt).size > 4;
                let bits = size * 8;
                let k = match (op, s) {
                    (BinOp::Shl, _) => ShiftKind::Lsl,
                    (_, true) => ShiftKind::Asr,
                    _ => ShiftKind::Lsr,
                };
                // a constant amount below the width: no check, no mask
                if let Some(n) = self.imm_of(b).filter(|&n| n < bits) {
                    let flag = match ovf {
                        Ovf::Branch(_) => None,
                        Ovf::Flag => {
                            let z = self.v();
                            self.push(I::Imm { rd: z, v: 0 });
                            Some(z)
                        }
                    };
                    if size <= 4 {
                        let ra = self.reg(a)?;
                        let rd = self.v();
                        if n == 0 {
                            self.push(I::Copy { rd, rs: ra });
                        } else {
                            self.push(I::Shift { k, s: false, rd, rm: ra, n: n as u8 });
                        }
                        if k == ShiftKind::Lsl {
                            self.norm(rd, t);
                        }
                        return Ok(Res { lo: rd, hi: rd, flag });
                    }
                    let (a0, a1) = self.reg2(a)?;
                    let (lo, hi) = self.shift64_const(k, a0, a1, n);
                    return Ok(Res { lo, hi, flag });
                }
                let (b0, b1) = self.reg2(b)?;
                // the amount's check first
                let flag = match ovf {
                    Ovf::Branch(l) => {
                        if b64 {
                            self.push(I::Cbz { nz: true, rn: b1, l });
                        }
                        self.push(I::Test { op: Test::Cmp, rn: b0, b: B2::Imm(bits) });
                        self.push(I::Bc(Cond::Hs, l));
                        None
                    }
                    Ovf::Flag => {
                        let f = self.v();
                        self.push(I::Test { op: Test::Cmp, rn: b0, b: B2::Imm(bits) });
                        self.push(I::SetCond { rd: f, c: Cond::Hs });
                        if b64 {
                            let g = self.v();
                            self.push(I::Dp { op: Dp::Orr, s: false, rd: g, rn: f, b: B2::R(b1) });
                            // nonzero when either: compare with 0
                            let h = self.v();
                            self.push(I::Test { op: Test::Cmp, rn: g, b: B2::Imm(0) });
                            self.push(I::SetCond { rd: h, c: Cond::Ne });
                            Some(h)
                        } else {
                            Some(f)
                        }
                    }
                };
                if size <= 4 {
                    let ra = self.reg(a)?;
                    let rd = self.v();
                    let m = self.v();
                    self.push(I::Dp { op: Dp::And, s: false, rd: m, rn: b0, b: B2::Imm(bits - 1) });
                    self.push(I::ShiftReg { k, s: false, rd, rn: ra, rm: m });
                    if k == ShiftKind::Lsl {
                        self.norm(rd, t);
                    }
                    return Ok(Res { lo: rd, hi: rd, flag });
                }
                let (a0, a1) = self.reg2(a)?;
                if let Some(n) = self.imm_of(b) {
                    let (lo, hi) = self.shift64_const(k, a0, a1, n & 63);
                    return Ok(Res { lo, hi, flag });
                }
                let m = self.v();
                self.push(I::Dp { op: Dp::And, s: false, rd: m, rn: b0, b: B2::Imm(63) });
                let name = match k {
                    ShiftKind::Lsl => "__aeabi_llsl",
                    ShiftKind::Asr => "__aeabi_lasr",
                    _ => "__aeabi_llsr",
                };
                let r = self.rt_call(name, &[a0, a1, m], 2);
                Ok(Res { lo: r[0], hi: r[1], flag })
            }
            _ => Err(err("CheckedBinOp of an unchecked op")),
        }
    }

    fn unop(&mut self, p: &Place, dl: L, op: UnOp, a: &Operand) -> R<()> {
        let t = self.op_ty(a)?;
        let l = self.l(t);
        if l.size > 4 {
            let (a0, a1) = self.reg2(a)?;
            let (lo, hi) = (self.v(), self.v());
            match op {
                UnOp::Not => {
                    self.push(I::Mvn { rd: lo, rm: a0 });
                    self.push(I::Mvn { rd: hi, rm: a1 });
                }
                UnOp::Neg if l.float.is_some() => {
                    self.push(I::Copy { rd: lo, rs: a0 });
                    self.push(I::Dp { op: Dp::Eor, s: false, rd: hi, rn: a1, b: B2::Imm(0x8000_0000) });
                }
                UnOp::Neg => {
                    let z = self.v();
                    self.push(I::Imm { rd: z, v: 0 });
                    self.push(I::Dp { op: Dp::Rsb, s: true, rd: lo, rn: a0, b: B2::Imm(0) });
                    self.push(I::Dp { op: Dp::Sbc, s: false, rd: hi, rn: z, b: B2::R(a1) });
                }
            }
            return self.put(p, dl, lo, hi);
        }
        let ra = self.reg(a)?;
        let rd = self.dst(p);
        let mut norm = false;
        match op {
            UnOp::Not if matches!(self.cx.tcx.kind(t), TyKind::Bool) => {
                self.push(I::Dp { op: Dp::Eor, s: false, rd, rn: ra, b: B2::Imm(1) });
            }
            UnOp::Not => {
                self.push(I::Mvn { rd, rm: ra });
                norm = true;
            }
            UnOp::Neg if l.float.is_some() => {
                self.push(I::Dp { op: Dp::Eor, s: false, rd, rn: ra, b: B2::Imm(0x8000_0000) });
            }
            UnOp::Neg => {
                self.push(I::Dp { op: Dp::Rsb, s: false, rd, rn: ra, b: B2::Imm(0) });
                norm = true;
            }
        }
        if norm {
            self.norm(rd, t);
        }
        self.put(p, dl, rd, rd)
    }

    fn cast(&mut self, p: &Place, k: CastKind, a: &Operand, to: TyId) -> R<()> {
        let ft = self.op_ty(a)?;
        let fl = self.l(ft);
        let tl = self.l(to);
        match k {
            CastKind::IntToInt => {
                let (a0, a1) = self.reg2(a)?;
                let fs = fl.signed() && !matches!(self.cx.tcx.kind(ft), TyKind::Bool | TyKind::Char);
                let ts = tl.signed();
                if tl.size > 4 {
                    if fl.size > 4 {
                        return self.put(p, tl, a0, a1);
                    }
                    let hi = self.v();
                    if fs {
                        self.push(I::Shift { k: ShiftKind::Asr, s: false, rd: hi, rm: a0, n: 31 });
                    } else {
                        self.push(I::Imm { rd: hi, v: 0 });
                    }
                    return self.put(p, tl, a0, hi);
                }
                // to 32 bits or less: the low word, normalized for `to`
                let keep = tl.size >= 4 || (fl.size < tl.size && (!fs || ts));
                if keep || matches!(self.cx.tcx.kind(to), TyKind::Bool) {
                    return self.put(p, tl, a0, a0);
                }
                let rd = self.dst(p);
                let e = ext_for(tl.size, ts).ok_or_else(|| err("lir: extension to an odd size"))?;
                self.push(I::Ext { op: e, rd, rm: a0 });
                self.put(p, tl, rd, rd)
            }
            CastKind::IntToFloat => {
                let (a0, a1) = self.reg2(a)?;
                let d = tl.float == Some(FloatTy::F64);
                let name = match (fl.size > 4, fl.signed(), d) {
                    (false, true, false) => "__aeabi_i2f",
                    (false, false, false) => "__aeabi_ui2f",
                    (true, true, false) => "__aeabi_l2f",
                    (true, false, false) => "__aeabi_ul2f",
                    (false, true, true) => "__aeabi_i2d",
                    (false, false, true) => "__aeabi_ui2d",
                    (true, true, true) => "__aeabi_l2d",
                    (true, false, true) => "__aeabi_ul2d",
                };
                let args: Vec<V> = if fl.size > 4 { vec![a0, a1] } else { vec![a0] };
                let r = self.rt_call(name, &args, if d { 2 } else { 1 });
                let hi = *r.last().unwrap();
                self.put(p, tl, r[0], hi)
            }
            CastKind::FloatToInt => {
                let (a0, a1) = self.reg2(a)?;
                let it = match self.cx.tcx.kind(to) {
                    TyKind::Int(i) => *i,
                    TyKind::Char => IntTy::U32,
                    TyKind::Bool => IntTy::U8,
                    _ => return Err(err("FloatToInt to a non-integer")),
                };
                let d = fl.size > 4;
                let name = match (d, it) {
                    (true, IntTy::I8) => "rs_f64_to_i8",
                    (true, IntTy::I16) => "rs_f64_to_i16",
                    (true, IntTy::I32 | IntTy::Isize) => "rs_f64_to_i32",
                    (true, IntTy::I64) => "rs_f64_to_i64",
                    (true, IntTy::U8) => "rs_f64_to_u8",
                    (true, IntTy::U16) => "rs_f64_to_u16",
                    (true, IntTy::U32 | IntTy::Usize) => "rs_f64_to_u32",
                    (true, IntTy::U64) => "rs_f64_to_u64",
                    (false, IntTy::I8) => "rs_f32_to_i8",
                    (false, IntTy::I16) => "rs_f32_to_i16",
                    (false, IntTy::I32 | IntTy::Isize) => "rs_f32_to_i32",
                    (false, IntTy::I64) => "rs_f32_to_i64",
                    (false, IntTy::U8) => "rs_f32_to_u8",
                    (false, IntTy::U16) => "rs_f32_to_u16",
                    (false, IntTy::U32 | IntTy::Usize) => "rs_f32_to_u32",
                    (false, IntTy::U64) => "rs_f32_to_u64",
                };
                let args: Vec<V> = if d { vec![a0, a1] } else { vec![a0] };
                let r = self.rt_call(name, &args, if tl.size > 4 { 2 } else { 1 });
                let hi = *r.last().unwrap();
                if tl.size < 4 {
                    // the C helpers' narrow results, normalized
                    self.norm(r[0], to);
                }
                self.put(p, tl, r[0], hi)
            }
            CastKind::FloatToFloat => {
                let (a0, a1) = self.reg2(a)?;
                match (fl.size, tl.size) {
                    (4, 8) => {
                        let r = self.rt_call("__aeabi_f2d", &[a0], 2);
                        self.put(p, tl, r[0], r[1])
                    }
                    (8, 4) => {
                        let r = self.rt_call("__aeabi_d2f", &[a0, a1], 1);
                        self.put(p, tl, r[0], r[0])
                    }
                    _ => self.put(p, tl, a0, a1),
                }
            }
            CastKind::Unsize => {
                let (a0, a1) = self.reg2(a)?;
                if fl.class == Class::Pair {
                    return self.put(p, tl, a0, a1);
                }
                let pt = pointee(self.cx, ft)?;
                let n = match self.cx.tcx.kind(pt) {
                    TyKind::Array(_, n) => *n,
                    _ => return Err(err("Unsize of a non-array pointee")),
                };
                let len = self.v();
                self.push(I::Imm { rd: len, v: n });
                self.put(p, tl, a0, len)
            }
            CastKind::FnToPtr => {
                let f = match a {
                    Operand::Const(Const { kind: ConstKind::FnAddr(f), .. }) => Some(*f),
                    _ => match self.cx.tcx.kind(ft) {
                        TyKind::FnDef(f, _) => Some(*f),
                        _ => None,
                    },
                };
                match f {
                    Some(f) => {
                        let s = self.cx.fn_sym(f)?;
                        let r = self.v();
                        self.push(I::Addr { rd: r, a: AddrK::Sym(s, 0) });
                        self.put(p, tl, r, r)
                    }
                    None => {
                        let (a0, a1) = self.reg2(a)?;
                        self.put(p, tl, a0, a1)
                    }
                }
            }
            CastKind::PtrToPtr => {
                let (a0, a1) = self.reg2(a)?;
                let hi = if tl.size > 4 { a1 } else { a0 };
                self.put(p, tl, a0, hi)
            }
        }
    }

    // ------------------------------------------------------------------
    // blocks and terminators

    fn loc_of(&self, sp: Sp) -> (u32, u32) {
        self.cx.line_col(self.body.file, sp.lo)
    }

    fn cold_ovf(&mut self, k: u32, sp: Sp) -> Lab {
        // a body's spans are in one file, where the start determines the
        // line and column
        let key = (sp.lo as u64) << 32 | k as u64;
        if self.ovf_ix.is_empty() {
            self.ovf_ix.resize((2 * self.body.blocks.len()).next_power_of_two(), EMPTY);
        }
        let m = self.ovf_ix.len() - 1;
        let mut h = (key as u32 ^ (key >> 32) as u32).wrapping_mul(0x9e37_79b1) as usize >> 7 & m;
        while self.ovf_ix[h].0 != key {
            if self.ovf_ix[h].0 == EMPTY.0 {
                let lab = self.f.lab();
                self.ovf_ix[h] = (key, lab);
                let loc = self.loc_of(sp);
                self.cold.push(Cold { lab, kind: Ck::Ovf(k), loc });
                return lab;
            }
            h = (h + 1) & m;
        }
        self.ovf_ix[h].1
    }

    fn cold_bounds(&mut self, index: V, len: V, sp: Sp) -> Lab {
        let loc = self.loc_of(sp);
        let lab = self.f.lab();
        self.cold.push(Cold { lab, kind: Ck::Bounds(index, len), loc });
        lab
    }

    fn assert_kind(msg: &AssertKind) -> Option<u32> {
        Some(match msg {
            AssertKind::Overflow(op) => ovf_kind(*op),
            AssertKind::OverflowNeg => OV_NEG,
            AssertKind::DivByZero => OV_DIV_ZERO,
            AssertKind::RemByZero => OV_REM_ZERO,
            AssertKind::Bounds { .. } => return None,
        })
    }

    fn lab(&self, b: Bb) -> R<Lab> {
        self.labs.get(b.0 as usize).copied().ok_or_else(|| err("block out of range"))
    }

    fn goto(&mut self, b: Bb) -> R<()> {
        let l = self.lab(b)?;
        self.push(I::B(l));
        Ok(())
    }

    fn block(&mut self, i: usize) -> R<()> {
        let body = self.body;
        let blk = &body.blocks[i];
        let stmts = &blk.stmts[self.skip[i] as usize..];
        let fdest = self.fdest[i].clone();
        if let Some((last, init)) = stmts.split_last() {
            if let StmtKind::Assign(p, rv) = &last.kind {
                let p = fdest.as_ref().unwrap_or(p);
                match &blk.term.kind {
                    TermKind::Assert { cond: Operand::Copy(cp) | Operand::Move(cp), expected, msg, target } => {
                        let copy = matches!(blk.term.kind, TermKind::Assert { cond: Operand::Copy(_), .. });
                        for s in init {
                            self.stmt(s)?;
                        }
                        if self.fused_assert(i, p, rv, cp, *expected, msg, blk.term.span, copy)? {
                            return self.goto(*target);
                        }
                        self.assign(p, rv)?;
                        return self.term(&blk.term);
                    }
                    TermKind::Goto(to) if fdest.is_none() => {
                        if let Some((t, yes, no)) = self.thread[to.0 as usize] {
                            if p.proj.is_empty() && p.local == t && self.threaded(init, rv, yes, no)? {
                                return Ok(());
                            }
                        }
                    }
                    TermKind::SwitchInt { discr, targets, otherwise } => {
                        if let Some((hit, miss)) = self.cmp_switch(p, rv, discr, targets, *otherwise)? {
                            for s in init {
                                self.stmt(s)?;
                            }
                            let Rvalue::BinOp(op, a, b) = rv else { unreachable!() };
                            let CmpRes::Cond(cond) = self.compare(*op, a, b)? else {
                                return Err(err("lir: a fused float compare"));
                            };
                            let next = hit.0 as usize == self.after[i];
                            let (h, m) = (self.lab(hit)?, self.lab(miss)?);
                            if next {
                                self.push(I::Bc(cond.invert(), m));
                                self.push(I::B(h));
                            } else {
                                self.push(I::Bc(cond, h));
                                self.push(I::B(m));
                            }
                            return Ok(());
                        }
                    }
                    _ => {}
                }
            }
        }
        for (k, s) in stmts.iter().enumerate() {
            match (&s.kind, &fdest) {
                (StmtKind::Assign(_, rv), Some(z)) if k + 1 == stmts.len() => self.assign(z, rv)?,
                _ => self.stmt(s)?,
            }
        }
        self.term(&blk.term)
    }

    /// A block ending `t = rv; goto S` with S a threaded switch on t
    /// ([`thread_plan`]): the statements before, then branches to S's
    /// targets on rv itself. False (nothing emitted) for an rv it can't
    /// branch on: then t is made and S tests it.
    fn threaded(&mut self, init: &[Stmt], rv: &Rvalue, yes: Bb, no: Bb) -> R<bool> {
        match rv {
            Rvalue::Use(_) => {}
            Rvalue::BinOp(op, a, _) if is_cmp(*op) => {
                let t = self.op_ty(a)?;
                if self.l(t).float.is_some() {
                    return Ok(false);
                }
            }
            _ => return Ok(false),
        }
        for s in init {
            self.stmt(s)?;
        }
        let (y, n) = (self.lab(yes)?, self.lab(no)?);
        let c = match rv {
            Rvalue::BinOp(op, a, b) => match self.compare(*op, a, b)? {
                CmpRes::Cond(c) => c,
                CmpRes::Val(_) => return Err(err("lir: a threaded float compare")),
            },
            Rvalue::Use(op) => match self.imm_of(op) {
                Some(v) => {
                    self.push(I::B(if v != 0 { y } else { n }));
                    return Ok(true);
                }
                None => {
                    let r = self.reg(op)?;
                    self.push(I::Test { op: Test::Cmp, rn: r, b: B2::Imm(0) });
                    Cond::Ne
                }
            },
            _ => return Err(err("lir: threading")),
        };
        self.push(I::Bc(c, y));
        self.push(I::B(n));
        Ok(true)
    }

    fn cmp_switch(&mut self, p: &Place, rv: &Rvalue, discr: &Operand, targets: &[(u64, Bb)], otherwise: Bb) -> R<Option<(Bb, Bb)>> {
        let Rvalue::BinOp(op, a, _) = rv else { return Ok(None) };
        if !is_cmp(*op) || !p.proj.is_empty() || plain_local(discr) != Some(p.local) || targets.len() != 1 {
            return Ok(None);
        }
        if self.uses[p.local.0 as usize] != 2 {
            return Ok(None);
        }
        let t = self.op_ty(a)?;
        if self.l(t).float.is_some() {
            return Ok(None);
        }
        let (v, b) = targets[0];
        Ok(match v {
            0 => Some((otherwise, b)),
            1 => Some((b, otherwise)),
            _ => None,
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn fused_assert(&mut self, i: usize, p: &Place, rv: &Rvalue, cp: &Place, expected: bool, msg: &AssertKind, span: Sp, copy: bool) -> R<bool> {
        match rv {
            Rvalue::CheckedBinOp(op, a, b) if !expected => {
                let Some(k) = Self::assert_kind(msg) else { return Ok(false) };
                // x + 1 or x - c, unsigned, that can't wrap: no branch
                let t = self.op_ty(a)?;
                let l = self.l(t);
                let q = match (op, self.imm_of(b)) {
                    (BinOp::Add, Some(1)) => Some(Q::NotMax(u64::MAX >> (64 - 8 * l.size))),
                    (BinOp::Sub, Some(c)) => Some(Q::Ge(c as u64)),
                    _ => None,
                };
                let at = self.body.blocks[i].stmts.len() - 1;
                let never = q.is_some_and(|q| !l.signed() && self.facts.holds(i, at, a, q));
                if self.fwd[i] {
                    let cold = if never { Lab(NEVER) } else { self.cold_ovf(k, span) };
                    let r = self.checked(*op, a, b, Ovf::Branch(cold))?;
                    let dt = self.place_ty(p)?;
                    let dl = self.l(dt);
                    self.put(p, dl, r.lo, r.hi)?;
                    return Ok(true);
                }
                let mut flag = p.clone();
                flag.proj.push(Proj::Field(1));
                if *cp != flag {
                    return Ok(false);
                }
                let cold = if never { Lab(NEVER) } else { self.cold_ovf(k, span) };
                let r = self.checked(*op, a, b, Ovf::Branch(cold))?;
                let mut q = p.clone();
                q.proj.push(Proj::Field(0));
                let rt = self.place_ty(&q)?;
                let rl = self.l(rt);
                self.put(&q, rl, r.lo, r.hi)?;
                if copy && !self.elided[p.local.0 as usize] {
                    let bt = self.place_ty(&flag)?;
                    let bl = self.l(bt);
                    let z = self.v();
                    self.push(I::Imm { rd: z, v: 0 });
                    self.put(&flag, bl, z, z)?;
                }
                Ok(true)
            }
            Rvalue::BinOp(op, a, b) if is_cmp(*op) => {
                if cp != p {
                    return Ok(false);
                }
                let t = self.op_ty(a)?;
                let l = self.l(t);
                if l.float.is_some() || !l.in_regs() || l.class == Class::Pair {
                    return Ok(false);
                }
                let dt = self.place_ty(p)?;
                let dl = self.l(dt);
                if let AssertKind::Bounds { len, index } = msg {
                    if *op == BinOp::Lt && expected && same(a, index) && same(b, len) && l.size <= 4 {
                        // (none if it can't fail)
                        let at = self.body.blocks[i].stmts.len() - 1;
                        if !self.facts.bound(b).is_some_and(|bd| self.facts.holds(i, at, a, Q::Lt(bd))) {
                            let ra = self.reg(a)?;
                            let (cold, rb) = match self.imm_of(b).filter(|&n| enc::test_imm_ok(Test::Cmp, n)) {
                                Some(n) => {
                                    let loc = self.loc_of(span);
                                    let lab = self.f.lab();
                                    self.cold.push(Cold { lab, kind: Ck::BoundsK(ra, n), loc });
                                    (lab, B2::Imm(n))
                                }
                                None => {
                                    let rb = self.reg(b)?;
                                    (self.cold_bounds(ra, rb, span), B2::R(rb))
                                }
                            };
                            self.push(I::Test { op: Test::Cmp, rn: ra, b: rb });
                            self.push(I::Bc(Cond::Hs, cold));
                        }
                        if copy && !self.elided[p.local.0 as usize] {
                            let o = self.v();
                            self.push(I::Imm { rd: o, v: 1 });
                            self.put(p, dl, o, o)?;
                        }
                        return Ok(true);
                    }
                    return Ok(false);
                }
                let Some(k) = Self::assert_kind(msg) else { return Ok(false) };
                let cold = self.cold_ovf(k, span);
                if l.size <= 4 && matches!(op, BinOp::Eq | BinOp::Ne) && self.imm_of(b) == Some(0) {
                    let ra = self.reg(a)?;
                    let fail_on_zero = (*op == BinOp::Eq) != expected;
                    self.push(I::Cbz { nz: !fail_on_zero, rn: ra, l: cold });
                } else {
                    let CmpRes::Cond(c) = self.compare(*op, a, b)? else { return Ok(false) };
                    self.push(I::Bc(if expected { c.invert() } else { c }, cold));
                }
                if copy && !self.elided[p.local.0 as usize] {
                    let o = self.v();
                    self.push(I::Imm { rd: o, v: expected as u32 });
                    self.put(p, dl, o, o)?;
                }
                Ok(true)
            }
            _ => Ok(false),
        }
    }

    /// Run the drop glue of a place's type, if it has one: a call with
    /// the place's address (a fat pointer for an unsized place).
    fn drop_place(&mut self, q: &Place) -> R<()> {
        let t = self.place_ty(q)?;
        if self.cx.box_dyn(t) {
            let (d, vt) = self.reg2(&Operand::Copy(q.clone()))?;
            self.drop_box_dyn(d, vt);
            return Ok(());
        }
        let Some(g) = self.cx.tcx.drop_glue_of(t) else { return Ok(()) };
        let s = self.cx.fn_sym(g)?;
        let uses = if self.l(t).class == Class::Unsized {
            let (p, n) = self.slice_parts(q)?;
            self.push(I::Copy { rd: V(0), rs: p });
            self.push(I::Copy { rd: V(1), rs: n });
            0b11
        } else {
            let Pl::Mem { base, off, .. } = self.place(q)? else { return Err(err("a drop of a register local")) };
            let r = self.addr(base, off);
            self.push(I::Copy { rd: V(0), rs: r });
            0b1
        };
        self.push(I::Call { to: To::Sym(s), uses, noret: false });
        Ok(())
    }

    fn term(&mut self, t: &Terminator) -> R<()> {
        match &t.kind {
            TermKind::Goto(b) => self.goto(*b),
            // borrowck's edge only (drop elaboration removes them)
            TermKind::FalseEdge { real, .. } => self.goto(*real),
            TermKind::Drop { place, target } => {
                self.drop_place(place)?;
                self.goto(*target)
            }
            TermKind::Return => {
                self.push(I::B(self.ret));
                Ok(())
            }
            TermKind::Unreachable => {
                self.push(I::Udf);
                Ok(())
            }
            TermKind::SwitchInt { discr, targets, otherwise } => self.switch(discr, targets, *otherwise),
            TermKind::Assert { cond, expected, msg, target } => {
                let r = self.reg(cond)?;
                let cold = match Self::assert_kind(msg) {
                    Some(k) => self.cold_ovf(k, t.span),
                    None => match msg {
                        AssertKind::Bounds { len, index } => {
                            let iv = self.reg(index)?;
                            let lv = self.reg(len)?;
                            self.cold_bounds(iv, lv, t.span)
                        }
                        _ => unreachable!(),
                    },
                };
                self.push(I::Cbz { nz: !*expected, rn: r, l: cold });
                self.goto(*target)
            }
            TermKind::Call { func, args, dest, target } => self.call(func, args, dest, *target),
        }
    }

    fn switch(&mut self, discr: &Operand, targets: &[(u64, Bb)], otherwise: Bb) -> R<()> {
        let t = self.op_ty(discr)?;
        let l = self.l(t);
        let mut other = self.lab(otherwise)?;
        let mut labs = Vec::new();
        for &(_, b) in targets {
            labs.push(self.lab(b)?);
        }
        // an unreachable otherwise (a match on every variant): the last
        // value needs no test, and a table no bounds check
        let unreach = unreachable_blk(self.body, otherwise) && !targets.is_empty();
        let mut targets = targets;
        if unreach && targets.len() < 4 {
            other = labs.pop().unwrap();
            targets = &targets[..targets.len() - 1];
        }
        if l.size > 4 {
            let (a0, a1) = self.reg2(discr)?;
            for (i, &(v, _)) in targets.iter().enumerate() {
                let (b0, b1) = (self.v(), self.v());
                self.push(I::Imm { rd: b0, v: v as u32 });
                self.push(I::Imm { rd: b1, v: (v >> 32) as u32 });
                self.push(I::Cmp64Eq { a0, a1, b0, b1 });
                self.push(I::Bc(Cond::Eq, labs[i]));
            }
            self.push(I::B(other));
            return Ok(());
        }
        let r = self.reg(discr)?;
        let norm = |v: u64| -> i64 {
            match l.class {
                Class::Int { size, signed: true } if size < 4 => {
                    let sh = 64 - 8 * size as u32;
                    ((v << sh) as i64) >> sh
                }
                Class::Int { signed: true, .. } => v as u32 as i32 as i64,
                _ => v as u32 as i64,
            }
        };
        let vals: Vec<i64> = targets.iter().map(|&(v, _)| norm(v)).collect();
        let (mut lo, mut hi) = (i64::MAX, i64::MIN);
        for &v in &vals {
            lo = lo.min(v);
            hi = hi.max(v);
        }
        let n = vals.len() as i64;
        if n >= 4 && hi - lo < 2 * n + 4 && hi - lo < 1024 {
            let span = (hi - lo + 1) as u32;
            let mut tab = vec![other; span as usize];
            for (i, &v) in vals.iter().enumerate().rev() {
                tab[(v - lo) as usize] = labs[i];
            }
            let mut ix = r;
            if lo != 0 {
                ix = self.v();
                let d = (-lo) as u32;
                if enc::dp_imm_ok(Dp::Add, Flags::Keep, d) {
                    self.push(I::Dp { op: Dp::Add, s: false, rd: ix, rn: r, b: B2::Imm(d) });
                } else {
                    let c = self.v();
                    self.push(I::Imm { rd: c, v: d });
                    self.push(I::Dp { op: Dp::Add, s: false, rd: ix, rn: r, b: B2::R(c) });
                }
            }
            let b2 = if enc::test_imm_ok(Test::Cmp, span) {
                B2::Imm(span)
            } else {
                let c = self.v();
                self.push(I::Imm { rd: c, v: span });
                B2::R(c)
            };
            if !unreach {
                self.push(I::Test { op: Test::Cmp, rn: ix, b: b2 });
                self.push(I::Bc(Cond::Hs, other));
            }
            self.push(I::Table { rn: ix, ls: tab.into_boxed_slice() });
            return Ok(());
        }
        for (i, &v) in vals.iter().enumerate() {
            let v = v as u32;
            if v == 0 {
                self.push(I::Cbz { nz: false, rn: r, l: labs[i] });
                continue;
            }
            let b2 = if enc::test_imm_ok(Test::Cmp, v) {
                B2::Imm(v)
            } else {
                let c = self.v();
                self.push(I::Imm { rd: c, v });
                B2::R(c)
            };
            self.push(I::Test { op: Test::Cmp, rn: r, b: b2 });
            self.push(I::Bc(Cond::Eq, labs[i]));
        }
        self.push(I::B(other));
        Ok(())
    }

    /// A call. A virtual one (plan 3.4) is method `k` of the vtable of
    /// its receiver, a `&dyn Trait` or `&mut dyn Trait` (data, vtable),
    /// called with the data pointer as `self` and then the other
    /// operands, its signature theirs and the destination's (contract
    /// 3.4.6). The slot is loaded once the arguments are in registers, as
    /// a fn pointer is: `ldr rX, [vt, #12 + 4k]`, `blx rX`. One
    /// `emit_call` site, which keeps it inlined here.
    fn call(&mut self, func: &Callee, args: &[Operand], dest: &Place, target: Option<Bb>) -> R<()> {
        let (params, ret, ext, self_v, args, tgt) = match (func, args.split_first()) {
            (Callee::Virtual(k, _), Some((recv, rest))) => {
                let (data, vt) = self.reg2(recv)?;
                let u8t = self.cx.tcx.intern(TyKind::Int(IntTy::U8));
                let mut ps = vec![self.cx.tcx.intern(TyKind::RawPtr(crate::ty::Mutbl::Not, u8t))];
                for a in rest {
                    ps.push(self.op_ty(a)?);
                }
                (ps, self.place_ty(dest)?, false, Some(data), rest, Tgt::Slot(vt, VT_METHODS + 4 * k))
            }
            _ => {
                let (p, r, e, _) = self.cx.sig(self.body, func)?;
                if p.len() != args.len() {
                    return Err(err("call: wrong argument count"));
                }
                (p, r, e, None, args, Tgt::Callee(func))
            }
        };
        self.emit_call(&params, ret, ext, self_v, args, tgt, dest, target)
    }

    /// The drop of a `Box<dyn Trait>` (data, vtable): rsrt's
    /// `rs_box_dyn_drop`, which runs the vtable's drop on the data (when
    /// it has one), then frees it with the vtable's size and align.
    fn drop_box_dyn(&mut self, data: V, vt: V) {
        self.rt_call("rs_box_dyn_drop", &[data, vt], 0);
    }

    /// A call with the signature (`params`, `ret`, `ext`): `self_v`, when
    /// given, is the first parameter's one word (a virtual call's data
    /// pointer) and `args` the rest.
    #[allow(clippy::too_many_arguments)]
    fn emit_call(&mut self, params: &[TyId], ret: TyId, ext: bool, self_v: Option<V>, args: &[Operand], tgt: Tgt, dest: &Place, target: Option<Bb>) -> R<()> {
        let abi = self.cx.abi(params, ret, ext);
        let dead = dest.proj.is_empty() && self.elided[dest.local.0 as usize];
        let mut regw: Vec<(u32, Option<V>)> = Vec::new();
        let mut stackw: Vec<(u32, V)> = Vec::new();
        // a result through memory: the destination's address, or a
        // scratch slot's (copied to the destination afterwards)
        let mut via: Option<(u32, TyId)> = None;
        if abi.ret == Ret::Indirect {
            let rt = self.place_ty(dest)?;
            let a = match if dead { None } else { Some(self.place(dest)?) } {
                Some(Pl::Mem { base, off, .. }) => self.addr(base, off),
                _ => {
                    let l = self.l(rt);
                    let slot = self.f.slot(l.size, l.align);
                    via = Some((slot, rt));
                    self.addr(Base::Slot(slot), 0)
                }
            };
            regw.push((0, Some(a)));
        }
        let first = self_v.is_some() as usize;
        if let Some(v) = self_v {
            for loc in &abi.args[0] {
                match *loc {
                    WLoc::Reg(r) => regw.push((r as u32, Some(v))),
                    WLoc::Stack(so) => stackw.push((so, v)),
                }
            }
        }
        for (i, op) in args.iter().enumerate() {
            let locs = &abi.args[i + first];
            if locs.is_empty() {
                continue;
            }
            match self.operand_v(op)? {
                Value::Flat(val) => {
                    let words = self.pack(&val, locs.len());
                    for (w, loc) in locs.iter().enumerate() {
                        match *loc {
                            WLoc::Reg(r) => regw.push((r as u32, words[w])),
                            WLoc::Stack(so) => {
                                if let Some(v) = words[w] {
                                    stackw.push((so, v));
                                }
                            }
                        }
                    }
                }
                Value::Mem { base, off, ty } => {
                    let l = self.l(ty);
                    let st: Vec<(u32, u32)> = locs
                        .iter()
                        .enumerate()
                        .filter_map(|(w, loc)| match *loc {
                            WLoc::Stack(so) => Some((w as u32, so)),
                            _ => None,
                        })
                        .collect();
                    if st.len() > 8 {
                        // the stack words as a block (any alignment)
                        let (w0, so0) = st[0];
                        let d = self.addr(Base::Out, so0 as i32);
                        let s = self.addr(base, off + 4 * w0 as i32);
                        let c = self.v();
                        self.push(I::Imm { rd: c, v: l.size - 4 * w0 });
                        self.rt_call("memcpy", &[d, s, c], 0);
                    } else {
                        for &(w, so) in &st {
                            let t = self.mem_word(base, off, l.size, l.align, w);
                            stackw.push((so, t));
                        }
                    }
                    for (w, loc) in locs.iter().enumerate() {
                        if let WLoc::Reg(r) = *loc {
                            let t = self.mem_word(base, off, l.size, l.align, w as u32);
                            regw.push((r as u32, Some(t)));
                        }
                    }
                }
            }
        }
        let to = match tgt {
            Tgt::Callee(Callee::Fn(f)) => To::Sym(self.cx.fn_sym(*f)?),
            Tgt::Callee(Callee::Ptr(op)) => match op {
                Operand::Const(Const { kind: ConstKind::FnAddr(f), .. }) => {
                    To::Sym(self.cx.fn_sym(*f)?)
                }
                _ => To::R(self.reg(op)?),
            },
            Tgt::Callee(Callee::Generic(..) | Callee::Trait(..) | Callee::Virtual(..)) => return Err(err("a generic call reached codegen")),
            Tgt::Slot(vt, off) => {
                let r = self.v();
                self.push(I::Ld { m: Mem::W, rt: r, base: Base::R(vt), off: off as i32 });
                To::R(r)
            }
        };
        for (so, v) in stackw {
            self.push(I::St { m: Mem::W, rt: v, base: Base::Out, off: so as i32 });
        }
        self.f.out = self.f.out.max(abi.stack);
        let mut mask = 0u8;
        for (r, w) in regw {
            match w {
                Some(v) => self.push(I::Copy { rd: V(r), rs: v }),
                None => self.push(I::Imm { rd: V(r), v: 0 }),
            }
            mask |= 1 << r;
        }
        self.push(I::Call { to, uses: mask, noret: target.is_none() });
        if let Some((slot, rt)) = via {
            if !dead {
                let v = Value::Mem { base: Base::Slot(slot), off: 0, ty: rt };
                self.write_v(dest, v)?;
            }
        }
        if let (Ret::Regs(n), false) = (abi.ret, dead) {
            let rt = self.place_ty(dest)?;
            let words: Vec<V> = (0..n).map(V).collect();
            match self.place(dest)? {
                Pl::Regs(ls) => {
                    let padded = is_agg(self.cx, rt);
                    self.unpack(&words, &ls, padded);
                    if ext {
                        if let [lf] = &ls[..] {
                            if lf.l.size < 4 {
                                self.norm(lf.w[0], rt);
                            }
                        }
                    }
                }
                Pl::Mem { base, off, .. } => {
                    let l = self.l(rt);
                    self.store_words(base, off, l.size, l.align, &words);
                }
            }
        }
        if let Some(b) = target {
            self.goto(b)?;
        }
        Ok(())
    }

    fn cold_blocks(&mut self) -> R<()> {
        let cold = core::mem::take(&mut self.cold);
        for c in cold {
            self.push(I::Bind(c.lab));
            match c.kind {
                Ck::Ovf(k) => {
                    self.push(I::Imm { rd: V(0), v: k });
                    self.push(I::Addr { rd: V(1), a: AddrK::Loc(c.loc.0, c.loc.1) });
                    self.push(I::Call { to: To::Ext("rs_panic_overflow"), uses: 0b11, noret: true });
                }
                Ck::Bounds(i, l) => {
                    self.push(I::Copy { rd: V(0), rs: i });
                    self.push(I::Copy { rd: V(1), rs: l });
                    self.push(I::Addr { rd: V(2), a: AddrK::Loc(c.loc.0, c.loc.1) });
                    self.push(I::Call { to: To::Ext("rs_panic_bounds"), uses: 0b111, noret: true });
                }
                Ck::BoundsK(i, n) => {
                    self.push(I::Copy { rd: V(0), rs: i });
                    self.push(I::Imm { rd: V(1), v: n });
                    self.push(I::Addr { rd: V(2), a: AddrK::Loc(c.loc.0, c.loc.1) });
                    self.push(I::Call { to: To::Ext("rs_panic_bounds"), uses: 0b111, noret: true });
                }
            }
        }
        Ok(())
    }
}
