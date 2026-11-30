//! Regions (plan 5.2 items 1, 2, 4, 7): renumbering, outlives constraints,
//! region values as point sets, and the universal-region check.
//!
//! Region ids: 0 is `'static`; 1..univ are the body's universal regions
//! (its signature's lifetimes); then one per reference slot of each local,
//! one per borrow (its loan region), and one per lifetime of each call's
//! instantiated signature.
//!
//! A region's value is a set of points plus, for each universal region
//! `u`, an end marker `end(u)` meaning "outlives `u`". Values start from
//! liveness (a region holds the points where a local whose type mentions
//! it is live), each loan region holds its own point, and each universal
//! region holds every point and its own end marker. Constraints `a: b`
//! (a ⊇ b) make a region's value the union of the starting values of all
//! regions reachable from it (`solve`).

use alloc::vec;
use alloc::vec::Vec;

use super::bitset::{words, BitMatrix, BitSet};
use super::dataflow::{self, Cfg};
use super::liveness;
use super::places::{self, relate, Rty, Src, Variance, NONE, STATIC};
use super::{Config, Cx, Report, UNCHECKED_SIG, UNCHECKED_TYPE};
use crate::ir::{AggKind, Body, BorrowKind, Callee, CastKind, Local, Operand, Place, Proj, Rvalue, StmtKind, TermKind};
use crate::ty::{Tcx, TyKind};

fn slots_of(tcx: &Tcx, sig_tys: &[crate::ty::TyId]) -> u32 {
    sig_tys.iter().map(|&t| places::nregions(tcx, t)).sum()
}

/// Give every local's references their regions.
pub fn renumber<'a>(tcx: &'a Tcx, body: &'a Body, use_sigs: bool, rep: &mut Report) -> Cx<'a> {
    let mut cx = Cx {
        tcx,
        body,
        cfg: Cfg::new(body),
        use_sigs,
        local_rty: Vec::with_capacity(body.locals.len()),
        pool: Vec::new(),
        univ: 1,
        own_sig: false,
        ret_univ: Vec::new(),
        nregions: 1,
        local_moves: BitSet::new(body.locals.len()),
        copy_params: tcx.fns.get(body.func.0 as usize).map_or(0, |f| f.copy_params),
        adt_var: places::AdtVariance::compute(tcx),
    };
    for (i, l) in body.locals.iter().enumerate() {
        if !tcx.is_copy_in(l.ty, cx.copy_params) {
            cx.local_moves.insert(i);
        }
    }
    let fd = tcx.fns.get(body.func.0 as usize);
    let sig = cx.sig(body.func).filter(|s| {
        fd.is_some_and(|fd| {
            let n = slots_of(tcx, &fd.params) + places::nregions(tcx, fd.ret);
            n as usize == s.refs.len()
                && fd.params.len() == body.arg_count as usize
                && s.refs.iter().all(|&l| l <= s.count)
        })
    });
    if let (Some(sig), Some(fd)) = (sig, fd) {
        // The universal regions are the lifetimes themselves.
        cx.own_sig = true;
        cx.univ = 1 + sig.count;
        cx.pool.extend(sig.refs.iter().copied());
        let mut off = 0;
        for i in 0..=body.arg_count as usize {
            let l = &body.locals[i];
            let sty = if i == 0 { fd.ret } else { fd.params[i - 1] };
            let off_i = if i == 0 { slots_of(tcx, &fd.params) } else { off };
            if i > 0 {
                off += places::nregions(tcx, sty);
            }
            if sty == l.ty {
                cx.local_rty.push(Rty { ty: l.ty, src: Src::Pool(0), off: off_i });
            } else {
                // The local's type doesn't match the signature: give it
                // fresh universal regions of its own, unrelated.
                let n = places::nregions(tcx, l.ty);
                cx.local_rty.push(Rty { ty: l.ty, src: Src::Pool(cx.pool.len() as u32), off: 0 });
                for _ in 0..n {
                    cx.pool.push(cx.univ);
                    cx.univ += 1;
                }
            }
        }
        for &r in &sig.refs[slots_of(tcx, &fd.params) as usize..] {
            cx.ret_univ.push(r);
        }
    } else {
        // Unknown lifetimes: each reference in the arguments and the return
        // type is a universal region of its own, and none is known to
        // outlive another, so relations between them aren't checked.
        let mut any = false;
        for i in 0..=body.arg_count as usize {
            let l = &body.locals[i];
            let n = places::nregions(tcx, l.ty);
            any |= n > 0;
            cx.local_rty.push(Rty { ty: l.ty, src: Src::Vars(cx.univ), off: 0 });
            if i == 0 {
                cx.ret_univ.extend(cx.univ..cx.univ + n);
            }
            cx.univ += n;
        }
        if any {
            // signature lifetimes unknown; relations between them not checked
            rep.unchecked(UNCHECKED_SIG, body.span);
        }
    }
    cx.nregions = cx.univ;
    for l in &body.locals[body.arg_count as usize + 1..] {
        let n = places::nregions(tcx, l.ty);
        cx.local_rty.push(Rty { ty: l.ty, src: Src::Vars(cx.nregions), off: 0 });
        cx.nregions += n;
    }
    cx
}

#[derive(Clone, Debug)]
pub struct Loan<'b> {
    /// Borrowed from the body: no copy per loan.
    pub place: &'b Place,
    pub kind: BorrowKind,
    pub region: u32,
    pub point: u32,
    /// The local the reference is stored in (for a two-phase borrow, its
    /// uses are the activations).
    pub dest: Option<Local>,
    /// Behind a shared reference or a raw pointer: such a loan never
    /// conflicts (rustc's `ignore_borrow`), but its region still counts.
    pub ignored: bool,
    /// Its place dies with its local: no deref of a reference or raw
    /// pointer on the way (a Box's contents do die with it).
    pub owned: bool,
}

const NOTHING: u32 = u32::MAX;

pub struct Constraints<'b> {
    pub cons: Vec<(u32, u32)>,
    pub loans: Vec<Loan<'b>>,
    /// Each local's row among the locals with regions (NOTHING without).
    pub lrow: Vec<u32>,
    pub nrows: usize,
    /// The def/use events of the locals with regions, by row.
    pub ev: liveness::Events,
    /// Regions a call argument requires to be 'static.
    pub to_static: Vec<u32>,
}

struct Gen<'x, 'a> {
    cx: &'x mut Cx<'a>,
    rep: &'x mut Report,
    out: Constraints<'a>,
    /// Temporaries rustc would promote to a `'static` constant.
    promoted: BitSet,
}

/// Temporaries rustc would promote to a `'static` constant (`&5`,
/// `&[1, 2]`, `&(1 + 2)`, `&S { v: 1 }`): a shared borrow of one never
/// conflicts and never dies. A temporary qualifies when it is assigned
/// once, not by a call, from an rvalue of constants and of qualifying
/// temporaries (read whole or by field: `&(1 + 2)` goes through the
/// overflow-checked tuple), and its type has no `Drop` glue. Arithmetic
/// that rustc refuses to promote (a division by a non-constant) counts
/// too: the permissive side.
fn promotable(cx: &Cx) -> BitSet {
    let body = cx.body;
    let n = body.locals.len();
    let mut def: Vec<Option<&Rvalue>> = vec![None; n];
    let mut bad = BitSet::new(n);
    for b in &body.blocks {
        for st in &b.stmts {
            if let StmtKind::Assign(p, rv) = &st.kind {
                let l = p.local.0 as usize;
                if !p.proj.is_empty() || def[l].is_some() {
                    bad.insert(l);
                }
                def[l] = Some(rv);
            }
        }
        if let TermKind::Call { dest, .. } = &b.term.kind {
            bad.insert(dest.local.0 as usize);
        }
    }
    for (i, d) in body.locals.iter().enumerate() {
        if d.kind != crate::ir::LocalKind::Temp || !no_drop(cx.tcx, d.ty, 4, cx.copy_params) {
            bad.insert(i);
        }
    }
    // Least fixpoint (temporaries are assigned once, so it is short).
    // Bit n + l: `l` is a promotable empty array, which rustc promotes
    // under `&mut` too (`&mut []`).
    let mut ok = BitSet::new(2 * n);
    loop {
        let mut changed = false;
        for l in 0..n {
            if ok.contains(l) || bad.contains(l) {
                continue;
            }
            let Some(rv) = def[l] else {
                continue;
            };
            let c = |o: &Operand| match o {
                Operand::Const(_) => true,
                Operand::Copy(p) | Operand::Move(p) => {
                    ok.contains(p.local.0 as usize) && p.proj.iter().all(|e| matches!(e, Proj::Field(_)))
                }
            };
            let konst = match rv {
                // `&&0`: a shared borrow of a promoted temporary is itself
                // a constant (rustc promotes the whole chain).
                Rvalue::Ref(BorrowKind::Shared, q) => q.proj.is_empty() && ok.contains(q.local.0 as usize),
                Rvalue::Use(o) | Rvalue::Repeat(o, _) | Rvalue::UnOp(_, o) | Rvalue::Cast(_, o, _) => c(o),
                Rvalue::BinOp(_, a, b) | Rvalue::CheckedBinOp(_, a, b) => c(a) && c(b),
                Rvalue::Aggregate(_, os) => os.iter().all(c),
                _ => false,
            };
            if konst {
                ok.insert(l);
                if matches!(rv, Rvalue::Aggregate(AggKind::Array(_), os) if os.is_empty()) {
                    ok.insert(n + l);
                }
                changed = true;
            }
        }
        if !changed {
            return ok;
        }
    }
}

/// Whether a value of type `t` has no drop glue (no ADT with a `Drop`
/// impl in it), looking `depth` ADTs deep (deeper: assumed to have some).
fn no_drop(tcx: &Tcx, t: crate::ty::TyId, depth: u32, cp: u64) -> bool {
    match tcx.kind(t) {
        TyKind::Tuple(ts) => ts.iter().all(|&x| no_drop(tcx, x, depth, cp)),
        TyKind::Closure(c, args) => places::upvar_tys(tcx, *c, args).is_some_and(|ts| ts.iter().all(|&x| no_drop(tcx, x, depth, cp))),
        // (`[T; 0]` has no glue whatever T: `&[]` promotes)
        TyKind::Array(_, 0) => true,
        TyKind::Array(x, _) | TyKind::Slice(x) => no_drop(tcx, *x, depth, cp),
        TyKind::Adt(a, args) => {
            if tcx.is_copy_in(t, cp) {
                return true;
            }
            let d = tcx.adt(*a);
            depth > 0
                && !d.has_drop
                && args.iter().all(|&x| no_drop(tcx, x, depth - 1, cp))
                && d.variants.iter().all(|v| {
                    v.fields.iter().all(|f| matches!(tcx.kind(f.ty), TyKind::Param(_)) || no_drop(tcx, f.ty, depth - 1, cp))
                })
        }
        TyKind::Param(_) => tcx.is_copy_in(t, cp),
        _ => true,
    }
}

impl<'a> Gen<'_, 'a> {
    fn rel(&mut self, a: Option<Rty>, b: Option<Rty>, v: Variance) {
        let (Some(a), Some(b)) = (a, b) else {
            return;
        };
        let cons = &mut self.out.cons;
        relate(self.cx.tcx, &self.cx.pool, &self.cx.adt_var, a, b, v, &mut |x, y| cons.push((x, y)));
    }
    fn pty(&mut self, p: &Place) -> Option<Rty> {
        let cx = &mut *self.cx;
        let r = places::place_ty_in(cx.tcx, &mut cx.pool, cx.local_rty[p.local.0 as usize], &p.proj).map(|pt| pt.r);
        if r.is_none() {
            // a place of a type borrowck can't follow
            self.rep.unchecked(UNCHECKED_TYPE, self.cx.body.span);
        }
        r
    }
    fn oty(&mut self, o: &Operand) -> Option<Rty> {
        match o {
            Operand::Copy(p) | Operand::Move(p) => self.pty(p),
            // Constants have only 'static regions: nothing to add.
            Operand::Const(_) => None,
        }
    }

    fn borrow(&mut self, point: u32, dest: &Place, k: BorrowKind, q: &'a Place) {
        let tcx = self.cx.tcx;
        let region = self.cx.nregions;
        self.cx.nregions += 1;
        let d = self.pty(dest);
        let qt = self.pty(q);
        if let Some(d) = d {
            if let TyKind::Ref(_, x) = tcx.kind(d.ty) {
                let dr = d.region(&self.cx.pool, 0);
                if dr != NONE {
                    self.out.cons.push((region, dr));
                }
                let inner = Rty { ty: *x, src: d.src, off: d.off + 1 };
                let v = if matches!(k, BorrowKind::Shared | BorrowKind::Fake) { Variance::Co } else { Variance::Inv };
                self.rel(qt, Some(inner), v);
            }
        }
        // Well-formedness of `&'r T`: `T: 'r`, every region of the borrowed
        // place's type outlives the loan (`&(&y)`: y's loan outlives the
        // temporary's).
        if let Some(qt) = qt {
            let cons = &mut self.out.cons;
            places::each_region(tcx, &self.cx.pool, qt, &mut |s| {
                if s != region {
                    cons.push((s, region));
                }
            });
        }
        // Reborrow constraints: each `&'q mut` dereferenced on the way
        // outlives the loan; a `&'q` ends the walk (plan 5.2 item 2).
        let base = self.cx.local_rty[q.local.0 as usize];
        let mut ignored = false;
        // The derefs on the way, innermost last (no allocation: places
        // with more than 8 derefs keep only the first 8, which can only
        // drop constraints).
        let mut found = [(NONE, crate::ty::Mutbl::Not); 8];
        let mut nfound = 0;
        places::deref_kinds(tcx, base, &q.proj, |_, k, pt| {
            if nfound < found.len() {
                found[nfound] = match k {
                    TyKind::Ref(m, _) => (pt.r.region(&self.cx.pool, 0), *m),
                    _ => (NONE, crate::ty::Mutbl::Not),
                };
                nfound += 1;
            }
            true
        });
        for &(r, m) in found[..nfound].iter().rev() {
            if r != NONE && r != region {
                self.out.cons.push((r, region));
            }
            if m == crate::ty::Mutbl::Not {
                ignored = true;
                break;
            }
        }
        if qt.is_none() && q.proj.contains(&Proj::Deref) {
            ignored = true;
        }
        let l = q.local.0 as usize;
        if q.proj.is_empty() && (k == BorrowKind::Shared && self.promoted.contains(l) || k == BorrowKind::Mut && self.promoted.contains(self.cx.body.locals.len() + l)) {
            ignored = true;
        }
        let dest_local = if dest.proj.is_empty() { Some(dest.local) } else { None };
        // deref_kinds reports every deref but a Box's; one it can't type
        // makes the loan ignored above.
        let owned = nfound == 0;
        self.out.loans.push(Loan { place: q, kind: k, region, point, dest: dest_local, ignored, owned });
    }

    /// An unsizing (or a cast) of `a` to `d`, a pointer to a dyn: `a`'s own
    /// region outlives `d`'s (both references), and every region of `a`'s
    /// pointee outlives `d`'s object lifetime. False if `d` isn't one.
    fn unsize(&mut self, a: Option<Rty>, d: Option<Rty>) -> bool {
        let tcx = self.cx.tcx;
        let (Some(d), Some(a)) = (d, a) else { return false };
        let pool = &self.cx.pool;
        let (TyKind::Ref(_, dt) | TyKind::RawPtr(_, dt), TyKind::Ref(_, at) | TyKind::RawPtr(_, at)) = (tcx.kind(d.ty), tcx.kind(a.ty)) else { return false };
        if !matches!(tcx.kind(*dt), TyKind::Dyn(..)) {
            return false;
        }
        let (dr, ar) = (matches!(tcx.kind(d.ty), TyKind::Ref(..)) as u32, matches!(tcx.kind(a.ty), TyKind::Ref(..)) as u32);
        let obj = d.region(pool, dr);
        let mut cons = Vec::new();
        if dr + ar == 2 {
            cons.push((a.region(pool, 0), d.region(pool, 0)));
        }
        for j in 0..places::nregions(tcx, *at) {
            cons.push((a.region(pool, ar + j), obj));
        }
        for (x, y) in cons {
            if x != y && x != NONE && y != NONE {
                self.out.cons.push((x, y));
            }
        }
        true
    }

    fn assign(&mut self, point: u32, p: &Place, rv: &'a Rvalue) {
        let tcx = self.cx.tcx;
        match rv {
            Rvalue::Use(o) | Rvalue::Cast(_, o, _) => {
                let (a, b) = (self.oty(o), self.pty(p));
                // A cast between dyn pointers (3.4: sema's at a coercion,
                // `&mut dyn Tr + 'static` to `&mut dyn Tr + '1`) relates as
                // an unsizing: the object lifetime shrinks even behind `&mut`.
                if matches!(rv, Rvalue::Cast(CastKind::PtrToPtr, ..)) && self.unsize(a, b) {
                    return;
                }
                self.rel(a, b, Variance::Co);
            }
            Rvalue::Ref(k, q) | Rvalue::Subslice(k, q, _, _) => self.borrow(point, p, *k, q),
            Rvalue::Repeat(o, _) => {
                let d = self.pty(p);
                if let Some(d) = d {
                    if let TyKind::Array(x, _) = tcx.kind(d.ty) {
                        let a = self.oty(o);
                        self.rel(a, Some(Rty { ty: *x, src: d.src, off: d.off }), Variance::Co);
                    }
                }
            }
            // An unsizing to a dyn (3.4.4, 3.4.8): `[data, vtable]`, the
            // thin data pointer's own region outliving the fat one's, and
            // every region of the pointee outliving the object lifetime.
            // Otherwise `slice_from_raw_parts` (std-lite), a thin raw
            // pointer and a length: its regions, if any (`&[T]`), get no
            // constraints, as rustc's (raw pointers carry none).
            Rvalue::Aggregate(AggKind::FatPtr(_), ops) => {
                let a = ops.first().and_then(|o| self.oty(o));
                let d = self.pty(p);
                self.unsize(a, d);
            }
            Rvalue::Aggregate(kind, ops) => {
                let Some(d) = self.pty(p) else {
                    return;
                };
                let pt = places::PlaceTy {
                    r: d,
                    variant: match kind {
                        AggKind::Adt(_, v, _) => Some(*v),
                        _ => None,
                    },
                };
                for (i, o) in ops.iter().enumerate() {
                    let pool = Some(&mut self.cx.pool);
                    let f = match kind {
                        AggKind::Array(_) => places::project_in(tcx, pool, pt, Proj::Index(Local(0))),
                        _ => places::project_in(tcx, pool, pt, Proj::Field(i as u32)),
                    };
                    let a = self.oty(o);
                    self.rel(a, f.map(|f| f.r), Variance::Co);
                }
            }
            _ => {}
        }
    }

    /// A user type annotation (`let r: &'static i32`): each slot it names
    /// is equal to the named region (rustc relates a local's user type
    /// invariantly): 'static, or the body's own signature lifetime n,
    /// which is universal region n. Unnamed slots, and a slot list that
    /// doesn't fit the local's type, add nothing (permissive).
    fn ascribe(&mut self, l: Local, slots: &[u32]) {
        let r = self.cx.local_rty[l.0 as usize];
        if slots.len() != places::nregions(self.cx.tcx, r.ty) as usize {
            // a type annotation borrowck can't follow
            self.rep.unchecked(UNCHECKED_TYPE, self.cx.body.span);
            return;
        }
        for (i, &u) in slots.iter().enumerate() {
            let target = match u {
                0 => STATIC,
                u32::MAX => continue,
                u if self.cx.own_sig && u < self.cx.univ => u,
                _ => continue,
            };
            let ri = r.region(&self.cx.pool, i as u32);
            if ri == NONE || ri == target {
                continue;
            }
            self.out.cons.push((ri, target));
            if target != STATIC {
                self.out.cons.push((target, ri));
            }
        }
        self.wf_written(r.ty, slots);
    }

    /// `let _: T = place;` (AscribePlace): the place's type is a subtype
    /// of the type written, slot by slot by variance (rustc's
    /// AscribeUserType with Covariant). Unwritten slots relate to nothing.
    fn ascribe_place(&mut self, p: &Place, slots: &[u32]) {
        let Some(r) = self.pty(p) else { return };
        if slots.len() != places::nregions(self.cx.tcx, r.ty) as usize {
            // a type annotation borrowck can't follow
            self.rep.unchecked(UNCHECKED_TYPE, self.cx.body.span);
            return;
        }
        let start = self.cx.pool.len() as u32;
        for &u in slots {
            let x = self.written(u).unwrap_or(NONE);
            self.cx.pool.push(x);
        }
        let w = Rty { ty: r.ty, src: Src::Pool(start), off: 0 };
        self.rel(Some(r), Some(w), Variance::Co);
        self.wf_written(r.ty, slots);
    }

    /// The type written must be well-formed (rustc proves the user type's
    /// WF): in each `&'x T`, T's regions written outlive the 'x written
    /// (`Option<&'b &'a u32>` needs 'a: 'b). Between written regions only:
    /// inferred slots are left to the relations.
    fn wf_written(&mut self, ty: crate::ty::TyId, slots: &[u32]) {
        let mut refs = Vec::new();
        places::ref_outlives(self.cx.tcx, ty, 0, &mut refs);
        for (x, lo, hi) in refs {
            let Some(outer) = self.written(slots[x as usize]) else { continue };
            for j in lo..hi {
                if let Some(inner) = self.written(slots[j as usize]) {
                    if inner != outer && inner != STATIC {
                        self.out.cons.push((inner, outer));
                    }
                }
            }
        }
    }

    /// A region written in Ascribe's encoding, as a region of this body:
    /// None for none written, or a lifetime borrowck doesn't know here.
    fn written(&self, u: u32) -> Option<u32> {
        match u {
            0 => Some(STATIC),
            u if u != u32::MAX && self.cx.own_sig && u < self.cx.univ => Some(u),
            _ => None,
        }
    }

    /// Region `r` made equal to the region written (`'static`: outlives
    /// it, which is all `'static` can be).
    fn equate(&mut self, r: u32, target: u32) {
        if r == NONE || r == target {
            return;
        }
        self.out.cons.push((r, target));
        if target != STATIC {
            self.out.cons.push((target, r));
        }
    }

    /// `asc`: the call's AscribeCall, (lts, targs), if any.
    fn call(&mut self, func: &Callee, args: &[Operand], dest: &Place, asc: Option<(&[u32], &[Vec<u32>])>) {
        let tcx = self.cx.tcx;
        // A generic callee (from a generic body), a trait method (its
        // declaration: `Self` is Param(0)), or an instance: the generic
        // fn's declared signature, by substitution below.
        let callee = match func {
            Callee::Generic(g, _) | Callee::Trait(g, _) | Callee::Virtual(_, g) => Some(*g),
            Callee::Fn(f) => Some(tcx.fns.get(f.0 as usize).and_then(|d| d.instance_of.as_ref()).map_or(*f, |i| i.0)),
            Callee::Ptr(_) => None,
        };
        let Some(f) = &callee else {
            // Fn pointer types have no region slots: nothing is related,
            // which matters (and is noted) only if references go through.
            let refs = args.iter().chain([&Operand::Move(dest.clone())]).any(|o| match o {
                Operand::Copy(p) | Operand::Move(p) => self.cx.place_ty(p).is_some_and(|t| places::nregions(tcx, t.r.ty) > 0),
                Operand::Const(_) => false,
            });
            if refs {
                // a call through a fn pointer; its lifetimes are not related
                self.rep.unchecked(super::UNCHECKED_FNPTR, self.cx.body.span);
            }
            return;
        };
        let Some(fd) = tcx.fns.get(f.0 as usize) else {
            return;
        };
        let nparams = slots_of(tcx, &fd.params);
        let nslots = nparams + places::nregions(tcx, fd.ret);
        let generic = fd.params.iter().chain([&fd.ret]).any(|&t| places::has_param(tcx, t));
        // A self type without region slots (`impl Acc`, which sema gives
        // as Some((Acc, []))) has nothing to prove at the call.
        if nslots == 0 && !generic && asc.is_none() && self.cx.sig(*f).is_none_or(|s| s.self_ty.as_ref().is_none_or(|(_, v)| v.is_empty())) {
            return;
        }
        let Some(sig) = self.cx.sig(*f).filter(|s| s.refs.len() == nslots as usize && s.refs.iter().all(|&l| l <= s.count))
        else {
            // a call to a function whose signature lifetimes are unknown
            self.rep.unchecked(UNCHECKED_SIG, self.cx.body.span);
            return;
        };
        // A generic callee: its signature for these argument types, which
        // stand for its parameter types (and the destination's for its
        // return type).
        let (count, refs, ptys, rty);
        let inst;
        let mut fresh: &[Option<(u32, u32)>] = &[];
        if generic {
            let mut ctys = Vec::with_capacity(args.len() + 1);
            for o in args.iter().chain([&Operand::Move(dest.clone())]) {
                match o {
                    Operand::Copy(p) | Operand::Move(p) => match self.cx.place_ty(p) {
                        Some(t) => ctys.push(t.r.ty),
                        None => return,
                    },
                    Operand::Const(c) => ctys.push(c.ty),
                }
            }
            let mut gtys = fd.params.clone();
            gtys.push(fd.ret);
            let Some(s) = places::subst_sig(tcx, sig.count, &sig.refs, &gtys, &ctys) else {
                // a generic call whose types borrowck can't line up
                self.rep.unchecked(UNCHECKED_SIG, self.cx.body.span);
                return;
            };
            inst = s;
            count = inst.count;
            refs = &inst.refs[..];
            fresh = &inst.params[..];
            rty = ctys.pop().unwrap();
            ptys = ctys;
        } else {
            (count, refs, ptys, rty) = (sig.count, &sig.refs[..], fd.params.clone(), fd.ret);
        }
        let nparams = slots_of(tcx, &ptys);
        // Instantiate the signature's lifetimes with fresh regions.
        let base = self.cx.nregions;
        self.cx.nregions += count;
        let start = self.cx.pool.len() as u32;
        for &l in refs {
            self.cx.pool.push(if l == 0 { STATIC } else { base + l - 1 });
        }
        let mut off = 0;
        for (i, &pty) in ptys.iter().enumerate() {
            let prm = Rty { ty: pty, src: Src::Pool(start), off };
            off += places::nregions(tcx, pty);
            if let Some(o) = args.get(i) {
                let a = self.oty(o);
                let n = self.out.cons.len();
                self.rel(a, Some(prm), Variance::Co);
                // An argument that must be 'static: data escaping (E0521).
                for k in n..self.out.cons.len() {
                    let (sup, sub) = self.out.cons[k];
                    if sub == STATIC {
                        self.out.to_static.push(sup);
                    }
                }
            }
        }
        let ret = Rty { ty: rty, src: Src::Pool(start), off: nparams };
        let d = self.pty(dest);
        self.rel(Some(ret), d, Variance::Co);
        // The callee's declared bounds (`where 'a: 'b`), between its
        // lifetimes as instantiated here; one to 'static makes the region
        // escape (E0521).
        let inst = |l: u32| if l == 0 { STATIC } else { base + l - 1 };
        for &(a, b) in &sig.bounds {
            if a > count || b > count {
                continue;
            }
            let (a, b) = (inst(a), inst(b));
            self.out.cons.push((a, b));
            if b == STATIC {
                self.out.to_static.push(a);
            }
        }
        // What the call names (AscribeCall): each lifetime written is the
        // callee's lifetime as instantiated here, and each region slot
        // written in a type argument is that slot of the type parameter's
        // fresh lifetimes (rustc's user type annotation on the callee).
        let (lts, targs) = asc.unwrap_or((&[], &[]));
        for (k, &u) in lts.iter().enumerate() {
            let l = k as u32 + 1;
            if let (true, Some(t)) = (l <= sig.count, self.written(u)) {
                self.equate(inst(l), t);
            }
        }
        for (n, slots) in targs.iter().enumerate() {
            let Some(&Some((first, len))) = fresh.get(n) else { continue };
            if slots.len() != len as usize {
                // a type argument borrowck can't follow
                self.rep.unchecked(UNCHECKED_TYPE, self.cx.body.span);
                continue;
            }
            for (j, &u) in slots.iter().enumerate() {
                if let Some(t) = self.written(u) {
                    self.equate(inst(first + j as u32), t);
                }
            }
        }
        // A method's impl self type must be well-formed for the lifetimes
        // instantiated here (`Foo::xmute(u)` with `Foo<'a, 'b: 'a>`): its
        // ADTs' declared bounds and its references' outlives, nothing a
        // field would imply (conservative: no constraint rustc might not
        // have on these inference variables).
        if let Some((t, slots)) = &sig.self_ty {
            if slots.len() == places::nregions(tcx, *t) as usize && slots.iter().all(|&l| l <= sig.count) {
                let mut wf = Vec::new();
                places::declared_wf(tcx, *t, 0, &mut wf);
                let at = |s: u32| if s == u32::MAX { STATIC } else { inst(slots[s as usize]) };
                for (a, b) in wf {
                    let (a, b) = (at(a), at(b));
                    if a != b && a != STATIC {
                        self.out.cons.push((a, b));
                        if b == STATIC {
                            self.out.to_static.push(a);
                        }
                    }
                }
            }
        }
        // `T: 'a`: every region of T's instantiation here outlives 'a.
        for &(n, a) in &sig.param_bounds {
            if a > sig.count {
                continue;
            }
            let Some(&Some((first, len))) = fresh.get(n as usize) else {
                // T not in the signature: the regions written in its
                // argument are all there is of it (`foo::<&'a u32>()` with
                // `T: 'static`). The general error, as rustc's, so not an
                // escape.
                let b = inst(a);
                for &u in targs.get(n as usize).map_or(&[][..], |v| &v[..]) {
                    if let Some(t) = self.written(u) {
                        self.out.cons.push((t, b));
                    }
                }
                continue;
            };
            let b = inst(a);
            for l in first..first + len {
                self.out.cons.push((inst(l), b));
                if b == STATIC {
                    self.out.to_static.push(inst(l));
                }
            }
        }
    }
}

/// Collect the outlives constraints and the loans of a body.
pub fn constraints<'a>(cx: &mut Cx<'a>, rep: &mut Report) -> Constraints<'a> {
    let promoted = promotable(cx);
    let mut lrow = vec![NOTHING; cx.local_rty.len()];
    let mut nrows = 0;
    for (l, r) in cx.local_rty.iter().enumerate() {
        if places::nregions(cx.tcx, r.ty) > 0 {
            lrow[l] = nrows as u32;
            nrows += 1;
        }
    }
    // The liveness events of those locals are collected in the same walk.
    let mut col = liveness::Collector::new(cx.cfg.points());
    let out = Constraints { cons: Vec::new(), loans: Vec::new(), lrow: Vec::new(), nrows, ev: liveness::Events::default(), to_static: Vec::new() };
    let mut g = Gen { cx, rep, out, promoted };
    let body = g.cx.body;
    for (bb, b) in body.blocks.iter().enumerate() {
        let mut asc = None;
        for (idx, s) in b.stmts.iter().enumerate() {
            let point = g.cx.cfg.point(bb, idx) as u32;
            match &s.kind {
                StmtKind::Assign(p, rv) => g.assign(point, p, rv),
                StmtKind::Ascribe(l, slots) => g.ascribe(*l, slots),
                StmtKind::AscribeCall { lts, targs } => asc = Some((&lts[..], &targs[..])),
                StmtKind::AscribePlace(p, slots) => g.ascribe_place(p, slots),
                _ => {}
            }
            col.point(body, &lrow, bb, idx, point);
        }
        if let TermKind::Call { func, args, dest, .. } = &b.term.kind {
            g.call(func, args, dest, asc);
        }
        let idx = b.stmts.len();
        col.point(body, &lrow, bb, idx, g.cx.cfg.point(bb, idx) as u32);
    }
    let mut out = g.out;
    out.ev = col.finish(nrows);
    out.lrow = lrow;
    out
}

/// Solved region values, for the regions borrowck asks about: each loan's
/// (which points it holds, which universal regions it outlives) and each
/// universal region's (which others it outlives).
///
/// A region's value is the union of the starting values of every region
/// reachable from it along `sup -> sub` constraint edges (that is what the
/// fixpoint of `a ⊇ b` computes). Only loan values are materialized, so
/// memory is loans × points, not regions × points: a local's liveness is
/// added to the loans that reach one of its regions while walking the
/// liveness results once.
pub struct Values {
    /// Row i: loan i's points, then one end marker per universal region.
    pub m: BitMatrix,
    pub points: usize,
    /// `univ[a]` holds b when universal a must outlive universal b.
    pub univ: BitMatrix,
    /// Each loan's point.
    pub issue: Vec<u32>,
    /// Activations of two-phase borrows, (point, loan), by point.
    pub acts: Vec<(u32, u32)>,
    /// Universal regions that reach a region a call argument requires to
    /// be 'static (their failing to outlive 'static is E0521).
    pub escapes: BitSet,
}

impl Values {
    #[inline(always)]
    pub fn contains(&self, loan: usize, p: usize) -> bool {
        self.m.contains(loan, p)
    }
    #[inline(always)]
    pub fn outlives_univ(&self, loan: usize, u: u32) -> bool {
        self.m.contains(loan, self.points + u as usize)
    }
}

/// Bytes `solve` needs: the loan values plus the reach sets of the locals
/// that have regions.
pub fn value_bytes(cx: &Cx, nloans: usize, with_regions: usize) -> usize {
    nloans * words(cx.cfg.points() + cx.univ as usize) * 4 + with_regions * words(nloans) * 4
}

struct Graph {
    off: Vec<u32>,
    adj: Vec<u32>,
}

impl Graph {
    fn new(n: usize, cons: &[(u32, u32)]) -> Graph {
        let mut off = vec![0u32; n + 1];
        for &(a, _) in cons {
            off[a as usize + 1] += 1;
        }
        for i in 0..n {
            off[i + 1] += off[i];
        }
        let mut adj = vec![0u32; cons.len()];
        let mut fill = off.clone();
        for &(a, b) in cons {
            adj[fill[a as usize] as usize] = b;
            fill[a as usize] += 1;
        }
        Graph { off, adj }
    }
    /// Every region reachable from `from` (itself included), once each.
    fn reach(&self, from: u32, stamp: &mut [u32], mark: u32, stack: &mut Vec<u32>, mut f: impl FnMut(u32)) {
        stack.clear();
        stack.push(from);
        stamp[from as usize] = mark;
        while let Some(r) = stack.pop() {
            f(r);
            let r = r as usize;
            for &w in &self.adj[self.off[r] as usize..self.off[r + 1] as usize] {
                if stamp[w as usize] != mark {
                    stamp[w as usize] = mark;
                    stack.push(w);
                }
            }
        }
    }
    fn bytes(&self) -> usize {
        (self.off.len() + self.adj.len()) * 4
    }
}

/// Drop-liveness (rustc's drop-live points and dropck): for each local
/// with a region a later drop of it can see, those regions (`regions`,
/// its row in `dreach`) and the def/drop events its drop-liveness walks
/// back from.
struct DropLive {
    /// Each region's drop row (NOTHING: none); empty when no local has one.
    owner: Vec<u32>,
    /// Per drop row: the events, in point order (as liveness::Events).
    ev: Vec<Vec<u32>>,
}

/// The drop rows of a body: a local gets one when a drop of it (or of a
/// part), maybe initialized there (not `Dead`), can see one of its
/// regions (places::drop_slots). It is drop-live backward from each such
/// drop until it is assigned whole, moved whole, or its storage starts or
/// ends (rustc stops where it isn't maybe initialized; stopping at a whole
/// move as well can only miss errors).
fn drop_live(cx: &Cx, lrow: &[u32], drops: &[super::moves::DropSite]) -> DropLive {
    let body = cx.body;
    let nr = cx.nregions as usize;
    let univ = cx.univ;
    let mut out = DropLive { owner: Vec::new(), ev: Vec::new() };
    let mut drow: Vec<u32> = Vec::new();
    let mut live_drop = BitSet::new(body.blocks.len());
    let mut slots = Vec::new();
    for site in drops {
        if site.style == super::moves::DropStyle::Dead {
            continue;
        }
        let TermKind::Drop { place, .. } = &body.blocks[site.bb.0 as usize].term.kind else { continue };
        let l = place.local.0 as usize;
        if lrow[l] == NOTHING {
            continue;
        }
        let Some(pt) = cx.place_ty(place) else { continue };
        let Src::Vars(base) = pt.r.src else { continue };
        slots.clear();
        places::drop_slots(cx.tcx, pt.r.ty, &mut slots);
        if slots.is_empty() {
            continue;
        }
        if out.owner.is_empty() {
            out.owner = vec![NOTHING; nr];
            drow = vec![NOTHING; body.locals.len()];
        }
        if drow[l] == NOTHING {
            drow[l] = out.ev.len() as u32;
            out.ev.push(Vec::new());
        }
        for &s in &slots {
            let r = (base + pt.r.off + s) as usize;
            if r >= univ as usize && r < nr {
                out.owner[r] = drow[l];
            }
        }
        live_drop.insert(site.bb.0 as usize);
    }
    if out.ev.is_empty() {
        return out;
    }
    let row = |p: &Place| if p.proj.is_empty() { drow[p.local.0 as usize] } else { NOTHING };
    let push = |ev: &mut Vec<Vec<u32>>, r: u32, point: u32, gen: bool| {
        if r != NOTHING {
            let e = &mut ev[r as usize];
            let x = point << 1 | gen as u32;
            if e.last().is_none_or(|&y| y >> 1 != point) {
                e.push(x);
            }
        }
    };
    for (bb, b) in body.blocks.iter().enumerate() {
        for (idx, st) in b.stmts.iter().enumerate() {
            let point = cx.cfg.point(bb, idx) as u32;
            match &st.kind {
                StmtKind::Assign(p, rv) => {
                    super::moves::rv_operands(rv, |o| {
                        if let Operand::Move(q) = o {
                            push(&mut out.ev, row(q), point, false);
                        }
                    });
                    push(&mut out.ev, row(p), point, false);
                }
                StmtKind::StorageLive(l) | StmtKind::StorageDead(l) => push(&mut out.ev, drow[l.0 as usize], point, false),
                _ => {}
            }
        }
        let point = cx.cfg.point(bb, b.stmts.len()) as u32;
        match &b.term.kind {
            TermKind::Drop { place, .. } if live_drop.contains(bb) => push(&mut out.ev, drow[place.local.0 as usize], point, true),
            TermKind::Call { args, dest, .. } => {
                for o in args {
                    if let Operand::Move(q) = o {
                        push(&mut out.ev, row(q), point, false);
                    }
                }
                push(&mut out.ev, row(dest), point, false);
            }
            _ => {}
        }
    }
    out
}

pub fn solve(cx: &Cx, c: &Constraints, cfg: &Config, rep: &mut Report, drops: &[super::moves::DropSite]) -> Option<Values> {
    #[cfg(test)]
    let mut t = std::time::Instant::now();
    #[cfg(not(test))]
    let mut t = ();
    let points = cx.cfg.points();
    let univ = cx.univ as usize;
    let nr = cx.nregions as usize;
    let nl = c.loans.len();
    let bytes = value_bytes(cx, nl, c.nrows);
    rep.stats.region_bytes = bytes;
    if bytes > cfg.max_region_bytes {
        rep.warn(cx.body.span, "function too large for borrow checking; accepted unchecked");
        return None;
    }
    // What each region is: a local's (its owner), a loan's, or neither.
    let mut owner = vec![NOTHING; nr];
    let lrow = &c.lrow;
    let nrows = c.nrows as u32;
    for (l, r) in cx.local_rty.iter().enumerate() {
        if lrow[l] == NOTHING {
            continue;
        }
        if let Src::Vars(base) = r.src {
            let n = places::nregions(cx.tcx, r.ty);
            for k in base + r.off..base + r.off + n {
                if k as usize >= univ {
                    owner[k as usize] = l as u32;
                }
            }
        }
    }
    let mut loan_of = vec![NOTHING; nr];
    for (i, l) in c.loans.iter().enumerate() {
        loan_of[l.region as usize] = i as u32;
    }
    let dl = drop_live(cx, lrow, drops);
    let mut dreach = BitMatrix::new(dl.ev.len(), nl);
    super::loans::lap(12, &mut t);
    let g = Graph::new(nr, &c.cons);
    let mut reach = BitMatrix::new(nrows as usize, nl);
    let mut m = BitMatrix::new(nl, points + univ);
    let mut stamp = vec![0u32; nr];
    let mut stack = Vec::new();
    for (i, l) in c.loans.iter().enumerate() {
        g.reach(l.region, &mut stamp, i as u32 + 1, &mut stack, |r| {
            let ru = r as usize;
            if ru < univ {
                m.insert_range(i, 0, points);
                m.insert(i, points + ru);
            } else if owner[ru] != NOTHING {
                reach.insert(lrow[owner[ru] as usize] as usize, i);
                if !dl.owner.is_empty() && dl.owner[ru] != NOTHING {
                    dreach.insert(dl.owner[ru] as usize, i);
                }
            } else if loan_of[ru] != NOTHING && loan_of[ru] != i as u32 {
                // A loan reached through a reborrow: the region holds its
                // point. Not the loan's own point, though: there the
                // region is created afresh, and reaching that point again
                // (around a loop) the old loan is in scope only if a local
                // still live there holds it, which its liveness adds.
                m.insert(i, c.loans[loan_of[ru] as usize].point as usize);
            }
        });
    }
    super::loans::lap(13, &mut t);
    let mut uv = BitMatrix::new(univ, univ);
    let mut to_static = BitSet::new(nr);
    for &r in &c.to_static {
        if (r as usize) < nr {
            to_static.insert(r as usize);
        }
    }
    let mut escapes = BitSet::new(univ);
    for u in 0..univ {
        let mark = (nl + 1 + u) as u32;
        g.reach(u as u32, &mut stamp, mark, &mut stack, |r| {
            if (r as usize) < univ {
                uv.insert(u, r as usize);
            }
            if to_static.contains(r as usize) {
                escapes.insert(u);
            }
        });
    }
    rep.stats.note_bytes(bytes + g.bytes() + nr * 12);
    drop((g, stamp, owner, loan_of));
    super::loans::lap(8, &mut t);
    // Liveness: a loan holds the points where a local with a region it
    // reaches is live (on entry). Only locals with a region some loan
    // reaches matter here (usually few), plus the destinations of
    // two-phase borrows, whose first uses are the activations.
    let body = cx.body;
    let mut useful: Vec<u32> = Vec::new();
    for l in 0..lrow.len() {
        if lrow[l] != NOTHING && reach.row(lrow[l] as usize).iter().any(|&w| w != 0) {
            useful.push(l as u32);
        }
    }
    super::loans::lap(9, &mut t);
    if !useful.is_empty() {
        // One local at a time: its live points, ORed into the rows of
        // the loans whose regions reach it, a word at a time.
        let mut live = BitSet::new(points);
        let mut dead = BitSet::new(points);
        let mut busy = BitSet::new(body.blocks.len());
        let mut stack = Vec::new();
        rep.stats.note_bytes(bytes + c.ev.bytes() + live.bytes() * 2);
        for &l in &useful {
            let row = lrow[l as usize] as usize;
            live.clear();
            liveness::walk(body, &cx.cfg, c.ev.of(row), &mut live, &mut dead, &mut busy, &mut stack);
            for (w, &bits) in reach.row(row).iter().enumerate() {
                let mut b = bits;
                while b != 0 {
                    let i = w * 32 + b.trailing_zeros() as usize;
                    b &= b - 1;
                    m.union_row_prefix(i, live.raw());
                }
            }
        }
    }
    // Drop-liveness: where a local is drop-live, the loans reaching the
    // regions its drop can see.
    if !dl.ev.is_empty() {
        let mut live = BitSet::new(points);
        let mut dead = BitSet::new(points);
        let mut busy = BitSet::new(body.blocks.len());
        let mut stack = Vec::new();
        for (k, ev) in dl.ev.iter().enumerate() {
            if dreach.row(k).iter().all(|&w| w == 0) {
                continue;
            }
            live.clear();
            liveness::walk(body, &cx.cfg, ev, &mut live, &mut dead, &mut busy, &mut stack);
            for (w, &bits) in dreach.row(k).iter().enumerate() {
                let mut b = bits;
                while b != 0 {
                    let i = w * 32 + b.trailing_zeros() as usize;
                    b &= b - 1;
                    m.union_row_prefix(i, live.raw());
                }
            }
        }
    }
    super::loans::lap(10, &mut t);
    let acts = super::loans::activations(&c.loans, lrow, &c.ev);
    super::loans::lap(11, &mut t);
    let issue = c.loans.iter().map(|l| l.point).collect();
    Some(Values { m, points, univ: uv, issue, acts, escapes })
}

/// For an error on loan `i` at point `from`: the first point, forward
/// from it within the loan's scope, that uses a local holding the loan
/// (rustc's "borrow later used here": why the loan is still live). Run
/// only on an error, so it rebuilds what `solve` freed: the regions the
/// loan's reaches, their locals, and those locals' uses.
pub fn later_use(cx: &Cx, c: &Constraints, exits: &[(u32, u32)], i: usize, from: usize) -> Option<usize> {
    let points = cx.cfg.points();
    let holds = holders(cx, c, i).1;
    let mut uses = BitSet::new(points);
    for l in holds.iter() {
        for &e in c.ev.of(c.lrow[l] as usize) {
            if e & 1 != 0 {
                uses.insert((e >> 1) as usize);
            }
        }
    }
    first_in_scope(cx, exits, i, from, &uses)
}

/// For an error on loan `i` at point `from` with no later use: the first
/// drop, forward within the loan's scope, of a value whose drop can see a
/// region holding the loan (drop-liveness: rustc's "borrow might be used
/// here, when `x` is dropped and runs the `Drop` code for type `T`").
pub fn drop_use(cx: &Cx, c: &Constraints, exits: &[(u32, u32)], drops: &[super::moves::DropSite], i: usize, from: usize) -> Option<usize> {
    let held = holders(cx, c, i).0;
    let body = cx.body;
    let mut uses = BitSet::new(cx.cfg.points());
    let mut slots = Vec::new();
    for site in drops {
        if site.style == super::moves::DropStyle::Dead {
            continue;
        }
        let bb = site.bb.0 as usize;
        let TermKind::Drop { place, .. } = &body.blocks[bb].term.kind else { continue };
        let Some(pt) = cx.place_ty(place) else { continue };
        let Src::Vars(base) = pt.r.src else { continue };
        slots.clear();
        places::drop_slots(cx.tcx, pt.r.ty, &mut slots);
        if slots.iter().any(|&s| held.contains((base + pt.r.off + s) as usize)) {
            uses.insert(cx.cfg.point(bb, body.blocks[bb].stmts.len()));
        }
    }
    first_in_scope(cx, exits, i, from, &uses)
}

/// The first point of `uses` forward from `from` (not `from` itself)
/// within loan `i`'s scope.
fn first_in_scope(cx: &Cx, exits: &[(u32, u32)], i: usize, from: usize, uses: &BitSet) -> Option<usize> {
    let points = cx.cfg.points();
    let mut out = BitSet::new(points);
    for &(p, l) in exits {
        if l as usize == i {
            out.insert(p as usize);
        }
    }
    // A walk of the CFG from `from`, block by block, stopping a path where
    // the loan leaves scope.
    let body = cx.body;
    let mut seen = BitSet::new(body.blocks.len());
    let mut work = vec![from];
    while let Some(start) = work.pop() {
        let (b, _) = cx.cfg.locate(start);
        let end = cx.cfg.point(b, body.blocks[b].stmts.len());
        for q in start..=end {
            if out.contains(q) && q != from {
                break;
            }
            if uses.contains(q) {
                return Some(q);
            }
            if q == end {
                dataflow::for_each_succ(&body.blocks[b].term, |s| {
                    if !seen.contains(s) {
                        seen.insert(s);
                        work.insert(0, cx.cfg.point(s, 0));
                    }
                });
            }
        }
    }
    None
}

/// The locals holding loan `i`: those with a region reached from the
/// loan's, not through a universal one (which holds every point, so
/// whatever it flows into, `self` say, doesn't hold this loan).
/// The regions holding loan `i` (reachable from its region), and the
/// locals with one of them.
fn holders(cx: &Cx, c: &Constraints, i: usize) -> (BitSet, BitSet) {
    let nr = cx.nregions as usize;
    let g = Graph::new(nr, &c.cons);
    let mut held = BitSet::new(nr);
    let mut stack = vec![c.loans[i].region];
    held.insert(c.loans[i].region as usize);
    while let Some(r) = stack.pop() {
        if r < cx.univ {
            continue;
        }
        let r = r as usize;
        for &w in &g.adj[g.off[r] as usize..g.off[r + 1] as usize] {
            if !held.contains(w as usize) {
                held.insert(w as usize);
                stack.push(w);
            }
        }
    }
    let mut holds = BitSet::new(cx.local_rty.len());
    for (l, r) in cx.local_rty.iter().enumerate() {
        let (row, Src::Vars(base)) = (c.lrow[l], r.src) else { continue };
        let lo = base + r.off;
        if row != NOTHING && (lo..lo + places::nregions(cx.tcx, r.ty)).any(|k| k >= cx.univ && held.contains(k as usize)) {
            holds.insert(l);
        }
    }
    (held, holds)
}

/// For a loan that flows into the return value: the first assignment to
/// the return place (or call writing it) fed by a local holding the loan,
/// or the loan's own borrow into it (rustc's "returning this value
/// requires that … is borrowed for '1").
pub fn return_use(cx: &Cx, c: &Constraints, i: usize) -> Option<usize> {
    let holds = holders(cx, c, i).1;
    let held = |l: Local| holds.contains(l.0 as usize);
    let body = cx.body;
    for (bb, b) in body.blocks.iter().enumerate() {
        for (idx, st) in b.stmts.iter().enumerate() {
            let p = cx.cfg.point(bb, idx);
            let StmtKind::Assign(dest, rv) = &st.kind else { continue };
            if dest.local.0 != 0 {
                continue;
            }
            let mut fed = p == c.loans[i].point as usize;
            if let Rvalue::Ref(_, q) | Rvalue::Subslice(_, q, _, _) = rv {
                fed |= held(q.local);
            }
            super::moves::rv_operands(rv, |o| {
                if let Operand::Copy(q) | Operand::Move(q) = o {
                    fed |= held(q.local);
                }
            });
            if fed {
                return Some(p);
            }
        }
        if let TermKind::Call { args, dest, .. } = &b.term.kind {
            let fed = args.iter().any(|o| matches!(o, Operand::Copy(q) | Operand::Move(q) if held(q.local)));
            if dest.local.0 == 0 && fed {
                return Some(cx.cfg.point(bb, b.stmts.len()));
            }
        }
    }
    None
}

/// Where each loan goes out of scope, from its value: like rustc's
/// `precompute_borrows_out_of_scope`, a walk of the CFG from the borrow
/// that stops at the first point on each path outside the loan's region.
/// With these, the loan value matrix can be freed before the loans
/// dataflow runs.
pub struct Scopes {
    /// (point, loan): the loan leaves scope on entry to the point. Sorted.
    pub exits: Vec<(u32, u32)>,
    /// Loans whose region outlives a universal region of the return type
    /// (an error on such a loan's local dying is E0515).
    pub to_ret: BitSet,
    /// Loans whose region outlives any universal region, `'static`
    /// included: they hold every point, the unwind paths' too.
    pub univ: BitSet,
}

pub fn scopes(cx: &Cx, v: &Values, nloans: usize) -> Scopes {
    let body = cx.body;
    let cfg = &cx.cfg;
    let mut exits = Vec::new();
    let mut to_ret = BitSet::new(nloans);
    let mut univ = BitSet::new(nloans);
    // A block is entered at its start (from a predecessor) or, for the
    // borrow's own block, just after the borrow: so a stamp per block, and
    // within a block a word scan for the first point outside the region.
    let mut stamp = vec![0u32; body.blocks.len()];
    let mut stack: Vec<u32> = Vec::new();
    for i in 0..nloans {
        if cx.ret_univ.iter().any(|&u| v.outlives_univ(i, u)) {
            to_ret.insert(i);
        }
        if (0..cx.univ).any(|u| v.outlives_univ(i, u)) {
            univ.insert(i);
        }
        let mark = i as u32 + 1;
        let row = v.m.row(i);
        let issue = v.issue[i] as usize;
        let (b0, _) = cfg.locate(issue);
        stack.clear();
        let end = |b: usize| cfg.point(b, body.blocks[b].stmts.len()) + 1;
        let mut enter = |b: usize, lo: usize, hi: usize, stack: &mut Vec<u32>, stamp: &mut [u32]| match first_zero(row, lo, hi) {
            Some(q) => exits.push((q as u32, i as u32)),
            None if hi == end(b) => dataflow::for_each_succ(&body.blocks[b].term, |s| {
                if stamp[s] != mark {
                    stamp[s] = mark;
                    stack.push(s as u32);
                }
            }),
            // Back at the borrow: the rest of the block is done.
            None => {}
        };
        // From the point after the borrow (a statement, so in its block).
        enter(b0, issue + 1, end(b0), &mut stack, &mut stamp);
        while let Some(b) = stack.pop() {
            let b = b as usize;
            let hi = if b == b0 { issue + 1 } else { end(b) };
            enter(b, cfg.point(b, 0), hi, &mut stack, &mut stamp);
        }
    }
    super::sort_pairs(&mut exits);
    #[cfg(test)]
    if super::tests::CROSSCHECK.with(|c| c.get()) {
        assert_eq!(exits, scopes_by_point(cx, v, nloans), "scopes");
    }
    Scopes { exits, to_ret, univ }
}

/// The first column in [lo, hi) of `w` that is clear.
fn first_zero(w: &[u32], lo: usize, hi: usize) -> Option<usize> {
    let mut c = lo;
    while c < hi {
        let word = !w[c / 32] & (!0u32 << (c % 32));
        if word != 0 {
            let z = (c & !31) + word.trailing_zeros() as usize;
            return (z < hi).then_some(z);
        }
        c = (c & !31) + 32;
    }
    None
}

/// `scopes`' exits found point by point, to check the word scans.
#[cfg(test)]
fn scopes_by_point(cx: &Cx, v: &Values, nloans: usize) -> Vec<(u32, u32)> {
    let body = cx.body;
    let mut exits = Vec::new();
    let mut stamp = vec![0u32; cx.cfg.points()];
    let mut stack: Vec<(u32, u32)> = Vec::new();
    for i in 0..nloans {
        let mark = i as u32 + 1;
        let (bb, idx) = cx.cfg.locate(v.issue[i] as usize);
        stack.clear();
        push_succs(body, bb, idx, &mut stack);
        while let Some((b, x)) = stack.pop() {
            let p = cx.cfg.point(b as usize, x as usize);
            if stamp[p] == mark {
                continue;
            }
            stamp[p] = mark;
            if !v.contains(i, p) {
                exits.push((p as u32, i as u32));
                continue;
            }
            push_succs(body, b as usize, x as usize, &mut stack);
        }
    }
    exits.sort_unstable();
    exits
}

#[cfg(test)]
fn push_succs(body: &Body, bb: usize, idx: usize, stack: &mut Vec<(u32, u32)>) {
    let b = &body.blocks[bb];
    if idx < b.stmts.len() {
        stack.push((bb as u32, idx as u32 + 1));
    } else {
        dataflow::for_each_succ(&b.term, |s| stack.push((s as u32, 0)));
    }
}

/// Plan 5.2 item 7: a universal region may outlive another only if a
/// declared or implied bound says so.
///
/// Not in a closure's body: what it needs between its universal regions
/// (its captures' slots, its environment reference, its parameters',
/// `'static`) are rustc's closure region requirements, propagated to the
/// creator. rsc accepts them instead (docs/rsc-m6-closures-borrowck.md 3):
/// a missed error, never a false reject. But for one: the environment
/// reference's lifetime is the call's own, so outliving any other
/// universal region is rustc's error too ("captured variable cannot escape
/// `FnMut` closure body", or the general one for an Fn). A closure's body
/// is known by its `_1`, the environment (`C`, `&C` or `&mut C`): no other
/// fn can name a closure type, and a body sema builds twice (a match
/// guard's closure) is caught too.
pub fn check_universal(cx: &Cx, v: &Values, rep: &mut Report) {
    if !cx.own_sig {
        return;
    }
    // In a closure's body: Some(the environment reference's region, if a
    // reference, and whether it is `&mut`).
    let closure = closure_env(cx);
    let u = cx.univ as usize;
    let mut known = BitMatrix::new(u, u);
    for a in 0..u {
        known.insert(a, a);
        known.insert(STATIC as usize, a);
    }
    let sig = cx.sig(cx.body.func).unwrap();
    for &(a, b) in &sig.bounds {
        if (a as usize) < u && (b as usize) < u {
            known.insert(a as usize, b as usize);
        }
    }
    // Implied bounds: `&'a T` in a parameter implies T's regions outlive 'a.
    let tcx = cx.tcx;
    for i in 1..=cx.body.arg_count as usize {
        implied(tcx, &cx.pool, cx.local_rty[i], &mut known, cx.univ, IMPLIED_DEPTH);
    }
    implied(tcx, &cx.pool, cx.local_rty[0], &mut known, cx.univ, IMPLIED_DEPTH);
    // A method's: its impl's self type, as a parameter's (`impl<'a, 'b>
    // Foo<'a, 'b>` with `Foo`'s `'b: 'a`, declared or from its fields).
    if let Some((t, slots)) = &sig.self_ty {
        if slots.len() == places::nregions(tcx, *t) as usize {
            let pool: Vec<u32> = slots.iter().map(|&l| if l == 0 { STATIC } else if l < cx.univ { l } else { NONE }).collect();
            implied(tcx, &pool, Rty { ty: *t, src: Src::Pool(0), off: 0 }, &mut known, cx.univ, IMPLIED_DEPTH);
        }
    }
    // Transitive closure (u is small).
    for k in 0..u {
        for a in 0..u {
            if known.contains(a, k) {
                known.union_rows(k, a);
            }
        }
    }
    // rustc's choice of error, for `a: b` unproven:
    // - E0621 when one is an elided parameter lifetime and the other is
    //   named and not 'static ("explicit lifetime required"), either way;
    // - E0521 when `b` is 'static and `a` must be 'static to be passed to
    //   a call ("borrowed data escapes");
    // - otherwise the general error, without a code.
    let elided = |r: u32| sig.elided.binary_search(&r).is_ok();
    let named = |r: u32| r != STATIC && !elided(r);
    for a in 1..u as u32 {
        for b in 0..u as u32 {
            if a != b && v.univ.contains(a as usize, b as usize) && !known.contains(a as usize, b as usize) {
                if let Some(env) = closure {
                    // rustc's: into a capture (or a parameter), E0521;
                    // into the result, "cannot escape" for an FnMut.
                    if let Some((_, m)) = env.filter(|e| e.0 == a) {
                        if b != STATIC && !cx.ret_univ.contains(&b) {
                            rep.err(cx.body.span, "E0521", "borrowed data escapes outside of closure");
                        } else {
                            rep.err_nocode(cx.body.span, if m { "captured variable cannot escape `FnMut` closure body" } else { "lifetime may not live long enough" });
                        }
                    }
                    continue;
                }
                let anon = if elided(a) && named(b) {
                    Some(a)
                } else if named(a) && elided(b) {
                    Some(b)
                } else {
                    None
                };
                // Not when the elided lifetime is `self`'s or also the
                // return type's (rustc's try_report_named_anon_conflict).
                let param = anon.and_then(|r| param_with(cx, r));
                let is_self = param == Some(1) && cx.body.locals[1].name == Some(crate::syntax::intern::sym::SELF_LOWER);
                let anon = anon.filter(|r| !is_self && !cx.ret_univ.contains(r));
                if anon.is_some() {
                    let sp = param.map_or(cx.body.span, |i| cx.body.locals[i].span);
                    rep.err(sp, "E0621", "explicit lifetime required in the type of this parameter");
                } else if b == STATIC && v.escapes.contains(a as usize) {
                    rep.err(cx.body.span, "E0521", "borrowed data escapes outside of function");
                } else {
                    rep.err_nocode(cx.body.span, "lifetime may not live long enough");
                }
            }
        }
    }
}

fn closure_env(cx: &Cx) -> Option<Option<(u32, bool)>> {
    let tcx = cx.tcx;
    let l = cx.body.locals.get(1).filter(|_| cx.body.arg_count > 0)?;
    let (t, env) = match tcx.kind(l.ty) {
        TyKind::Ref(m, t) => (*t, Some((cx.local_rty[1].region(&cx.pool, 0), *m == crate::ty::Mutbl::Mut))),
        _ => (l.ty, None),
    };
    matches!(tcx.kind(t), TyKind::Closure(..)).then_some(env)
}

/// The first parameter (its local) whose type has universal region `r`.
fn param_with(cx: &Cx, r: u32) -> Option<usize> {
    (1..=cx.body.arg_count as usize).find(|&i| {
        let mut has = false;
        places::each_region(cx.tcx, &cx.pool, cx.local_rty[i], &mut |s| has |= s == r);
        has
    })
}

/// How many nested ADTs `implied` looks into.
const IMPLIED_DEPTH: u32 = 4;

/// Bounds implied by a parameter or return type `t`: `&'a T` implies T's
/// regions outlive 'a; an ADT implies its declared bounds and, as rustc
/// infers them, the bounds its fields' types imply (to a few levels of
/// nested ADTs: a recursive type ends there).
fn implied(tcx: &Tcx, pool: &[u32], t: Rty, known: &mut BitMatrix, u: u32, depth: u32) {
    match tcx.kind(t.ty) {
        TyKind::Ref(_, x) => {
            let r = t.region(pool, 0);
            let inner = Rty { ty: *x, src: t.src, off: t.off + 1 };
            if r < u {
                places::each_region(tcx, pool, inner, &mut |s| {
                    if s < u {
                        known.insert(s as usize, r as usize);
                    }
                });
            }
            implied(tcx, pool, inner, known, u, depth);
        }
        TyKind::Tuple(ts) => {
            let mut off = t.off;
            for &x in ts {
                implied(tcx, pool, Rty { ty: x, src: t.src, off }, known, u, depth);
                off += places::nregions(tcx, x);
            }
        }
        TyKind::Closure(c, args) => {
            let mut off = t.off;
            for x in places::upvar_tys(tcx, *c, args).unwrap_or_default() {
                implied(tcx, pool, Rty { ty: x, src: t.src, off }, known, u, depth);
                off += places::nregions(tcx, x);
            }
        }
        TyKind::Adt(a, ts) => {
            let lt = places::lifetimes(tcx, *a);
            if let Some(ar) = tcx.adt_regions(*a).filter(|_| lt > 0) {
                let slot = |l: u32| if l == 0 { STATIC } else { t.region(pool, l - 1) };
                for &(x, y) in &ar.bounds {
                    let (x, y) = (slot(x), slot(y));
                    if x < u && y < u {
                        known.insert(x as usize, y as usize);
                    }
                }
                if depth > 0 {
                    for (v, fields) in tcx.adt(*a).variants.iter().enumerate() {
                        for n in 0..fields.fields.len() {
                            let pt = places::PlaceTy { r: t, variant: Some(v as u32) };
                            if let Some(f) = places::project(tcx, pt, Proj::Field(n as u32)) {
                                implied(tcx, pool, f.r, known, u, depth - 1);
                            }
                        }
                    }
                }
            }
            let mut off = t.off + lt;
            for &x in ts {
                implied(tcx, pool, Rty { ty: x, src: t.src, off }, known, u, depth);
                off += places::nregions(tcx, x);
            }
        }
        TyKind::Array(x, _) | TyKind::Slice(x) | TyKind::RawPtr(_, x) => {
            implied(tcx, pool, Rty { ty: *x, src: t.src, off: t.off }, known, u, depth)
        }
        _ => {}
    }
}
