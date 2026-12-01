//! Place types with their regions, and place overlap (plan 5.2 items 1, 6).
//!
//! IR types carry no regions. Borrowck numbers the references in a type in
//! depth-first pre-order: a `&` comes before the references in its pointee;
//! fn pointer and fn item types have none (theirs are higher-ranked). A
//! type `t` with region slots `0..nregions(t)` is placed somewhere by a
//! `Src`: a contiguous range of region variables (a renumbered local), all
//! `'static` (a field type of a struct without lifetime parameters), a
//! list of region ids in the slot pool (an instantiated or universal
//! signature), or unknown.
//!
//! The slot rule is `AdtRegions`' (shared with `SigRegions`): a `&` is one
//! slot, then its pointee's; an ADT with lifetime parameters one slot per
//! parameter, then its type arguments'; tuples, arrays and slices their
//! elements'; a raw pointer only its pointee's; fn pointers none.

use alloc::vec::Vec;

use crate::ir::{Body, Local, Place, Proj};
use crate::ty::{Mutbl, Tcx, TyId, TyKind};

/// Region 0 is `'static`.
pub const STATIC: u32 = 0;
/// A slot whose region borrowck doesn't know (constraints on it are dropped,
/// which only makes the check more permissive).
pub const NONE: u32 = u32::MAX;

pub fn nregions(tcx: &Tcx, t: TyId) -> u32 {
    nregions_in(tcx, t, &[])
}

/// `nregions` of `t` where `Param(n)` stands for `frames.last()[n]`, a
/// type of the frames before it (a closure's upvar types are in its
/// parent's generics, given by the closure type's arguments): exact
/// without interning the substituted types. A closure's slots are its
/// upvar types', in order, as a tuple's.
fn nregions_in(tcx: &Tcx, t: TyId, frames: &[&[TyId]]) -> u32 {
    match tcx.kind(t) {
        TyKind::Ref(_, x) => 1 + nregions_in(tcx, *x, frames),
        TyKind::RawPtr(_, x) | TyKind::Array(x, _) | TyKind::Slice(x) => nregions_in(tcx, *x, frames),
        TyKind::Tuple(ts) => ts.iter().map(|&x| nregions_in(tcx, x, frames)).sum(),
        TyKind::Adt(a, ts) => lifetimes(tcx, *a) + ts.iter().map(|&x| nregions_in(tcx, x, frames)).sum::<u32>(),
        // 3.4.8: the object lifetime only (its arguments give none)
        TyKind::Dyn(..) => 1,
        TyKind::Param(n) => match frames.split_last() {
            Some((top, rest)) => top.get(*n as usize).map_or(0, |&x| nregions_in(tcx, x, rest)),
            None => 0,
        },
        TyKind::Closure(c, ts) => {
            let Some(d) = tcx.closures.get(c.0 as usize) else { return 0 };
            let mut fs: Vec<&[TyId]> = frames.to_vec();
            fs.push(ts);
            d.upvars.iter().map(|u| nregions_in(tcx, u.ty, &fs)).sum()
        }
        _ => 0,
    }
}

/// A closure's environment field types (its upvars'), with its parent's
/// arguments substituted. None if a substituted type isn't interned
/// (borrowck can't intern): callers are then permissive.
pub fn upvar_tys(tcx: &Tcx, c: crate::ty::ClosureId, args: &[TyId]) -> Option<Vec<TyId>> {
    let d = tcx.closures.get(c.0 as usize)?;
    let id = identity(tcx, args);
    d.upvars.iter().map(|u| if id { Some(u.ty) } else { subst_ro(tcx, u.ty, args) }).collect()
}

/// Each `&'x T` in `t`, as (x's slot, the slots of T): T's regions must
/// outlive 'x for the type to be well-formed (all of T's regions, an
/// ADT's arguments included: rustc's outlives components). Slots from
/// `off`.
pub fn ref_outlives(tcx: &Tcx, t: TyId, off: u32, out: &mut Vec<(u32, u32, u32)>) {
    match tcx.kind(t) {
        TyKind::Ref(_, x) => {
            let n = nregions(tcx, *x);
            if n > 0 {
                out.push((off, off + 1, off + 1 + n));
            }
            ref_outlives(tcx, *x, off + 1, out);
        }
        TyKind::RawPtr(_, x) | TyKind::Array(x, _) | TyKind::Slice(x) => ref_outlives(tcx, *x, off, out),
        TyKind::Tuple(ts) => {
            let mut o = off;
            for &x in ts {
                ref_outlives(tcx, x, o, out);
                o += nregions(tcx, x);
            }
        }
        TyKind::Closure(c, args) => {
            let mut o = off;
            for x in upvar_tys(tcx, *c, args).unwrap_or_default() {
                ref_outlives(tcx, x, o, out);
                o += nregions(tcx, x);
            }
        }
        TyKind::Adt(a, ts) => {
            let mut o = off + lifetimes(tcx, *a);
            for &x in ts {
                ref_outlives(tcx, x, o, out);
                o += nregions(tcx, x);
            }
        }
        _ => {}
    }
}

/// The outlives a type's well-formedness declares, as slot pairs (sup,
/// sub) from `off` (u32::MAX for 'static): each `&'x T`'s (T's slots
/// outlive x, as `ref_outlives`) and each ADT's declared bounds (`struct
/// Foo<'a, 'b: 'a>`), not what its fields would imply.
pub fn declared_wf(tcx: &Tcx, t: TyId, off: u32, out: &mut Vec<(u32, u32)>) {
    let mut refs = Vec::new();
    ref_outlives(tcx, t, off, &mut refs);
    for (x, lo, hi) in refs {
        out.extend((lo..hi).map(|j| (j, x)));
    }
    adt_bounds(tcx, t, off, out);
}

fn adt_bounds(tcx: &Tcx, t: TyId, off: u32, out: &mut Vec<(u32, u32)>) {
    match tcx.kind(t) {
        TyKind::Ref(_, x) => adt_bounds(tcx, *x, off + 1, out),
        TyKind::RawPtr(_, x) | TyKind::Array(x, _) | TyKind::Slice(x) => adt_bounds(tcx, *x, off, out),
        TyKind::Tuple(ts) => {
            let mut o = off;
            for &x in ts {
                adt_bounds(tcx, x, o, out);
                o += nregions(tcx, x);
            }
        }
        TyKind::Closure(c, args) => {
            let mut o = off;
            for x in upvar_tys(tcx, *c, args).unwrap_or_default() {
                adt_bounds(tcx, x, o, out);
                o += nregions(tcx, x);
            }
        }
        TyKind::Adt(a, ts) => {
            let lt = lifetimes(tcx, *a);
            if let Some(ar) = tcx.adt_regions(*a).filter(|_| lt > 0) {
                let slot = |l: u32| if l == 0 { u32::MAX } else { off + l - 1 };
                out.extend(ar.bounds.iter().map(|&(x, y)| (slot(x), slot(y))));
            }
            let mut o = off + lt;
            for &x in ts {
                adt_bounds(tcx, x, o, out);
                o += nregions(tcx, x);
            }
        }
        _ => {}
    }
}

/// Whether `t` is std's `Box<T>`, whose `Deref` projection is its owned
/// contents (M5 5b: `(*b)` moves, partial moves, drops through it).
#[inline]
pub fn is_box(tcx: &Tcx, t: TyId) -> bool {
    tcx.lang.boxed.is_some() && matches!(tcx.kind(t), TyKind::Adt(a, _) if tcx.lang.boxed == Some(*a))
}

/// The number of lifetime parameters of an ADT (its first slots).
#[inline(always)]
pub fn lifetimes(tcx: &Tcx, a: crate::ty::AdtId) -> u32 {
    if tcx.adt_regions.is_empty() {
        return 0;
    }
    tcx.adt_regions(a).map_or(0, |r| r.count)
}

/// A generic signature's lifetimes for one call: `gtys` are the callee's
/// declared parameter and return types (with `Param`s), `ctys` the
/// caller's argument and destination types (the same types with the
/// parameters substituted, as type checking made them). A slot of the
/// declared types takes its lifetime from `refs`; at `Param(n)`, the
/// caller type's slots get fresh lifetimes (numbered after `count`), the
/// same ones at every occurrence of `Param(n)`, as rustc instantiates `T`
/// with a type of fresh region variables. Returns the lifetime count,
/// the slots' lifetimes and each parameter's fresh ones, or None when the
/// types don't line up (a
/// coercion, say: the call is then left unrelated, which can only miss
/// errors).
pub fn subst_sig(tcx: &Tcx, count: u32, refs: &[u32], gtys: &[TyId], ctys: &[TyId]) -> Option<SubstSig> {
    struct W<'a> {
        tcx: &'a Tcx,
        refs: &'a [u32],
        k: usize,
        fresh: Vec<Option<(u32, u32)>>,
        next: u32,
        out: Vec<u32>,
    }
    impl W<'_> {
        fn sig(&mut self) -> Option<()> {
            let r = *self.refs.get(self.k)?;
            self.k += 1;
            self.out.push(r);
            Some(())
        }
        fn walk(&mut self, g: TyId, c: TyId) -> Option<()> {
            let tcx = self.tcx;
            match (tcx.kind(g), tcx.kind(c)) {
                (TyKind::Param(n), _) => {
                    let (n, len) = (*n as usize, nregions(tcx, c));
                    if self.fresh.len() <= n {
                        self.fresh.resize(n + 1, None);
                    }
                    let next = &mut self.next;
                    let (s, l) = *self.fresh[n].get_or_insert_with(|| {
                        *next += len;
                        (*next - len, len)
                    });
                    (l == len).then(|| self.out.extend(s..s + l))
                }
                (TyKind::Ref(_, gx), TyKind::Ref(_, cx)) => {
                    self.sig()?;
                    self.walk(*gx, *cx)
                }
                (TyKind::RawPtr(_, gx), TyKind::RawPtr(_, cx))
                | (TyKind::Array(gx, _), TyKind::Array(cx, _))
                | (TyKind::Slice(gx), TyKind::Slice(cx)) => self.walk(*gx, *cx),
                (TyKind::Tuple(gs), TyKind::Tuple(cs)) if gs.len() == cs.len() => {
                    gs.iter().zip(cs).try_for_each(|(&g, &c)| self.walk(g, c))
                }
                // A closure's upvars, each side under its own arguments
                // (the body's own signature names the closure type with
                // the parent's parameters).
                (TyKind::Closure(a, gs), TyKind::Closure(b, cs)) if a == b => {
                    let (g, c) = (upvar_tys(tcx, *a, gs)?, upvar_tys(tcx, *b, cs)?);
                    g.iter().zip(&c).try_for_each(|(&g, &c)| self.walk(g, c))
                }
                (TyKind::Dyn(a, _), TyKind::Dyn(b, _)) if a == b => self.sig(),
                (TyKind::Adt(a, gs), TyKind::Adt(b, cs)) if a == b && gs.len() == cs.len() => {
                    for _ in 0..lifetimes(tcx, *a) {
                        self.sig()?;
                    }
                    gs.iter().zip(cs).try_for_each(|(&g, &c)| self.walk(g, c))
                }
                _ => (nregions(tcx, g) == 0 && nregions(tcx, c) == 0).then_some(()),
            }
        }
    }
    if gtys.len() != ctys.len() {
        return None;
    }
    let mut w = W { tcx, refs, k: 0, fresh: Vec::new(), next: count + 1, out: Vec::new() };
    for (&g, &c) in gtys.iter().zip(ctys) {
        w.walk(g, c)?;
    }
    (w.k == refs.len()).then(|| SubstSig { count: w.next - 1, refs: w.out, params: w.fresh })
}

/// A generic signature as instantiated for one call (`subst_sig`).
pub struct SubstSig {
    /// Its lifetimes: the declared ones, then the fresh ones.
    pub count: u32,
    /// Each slot's lifetime.
    pub refs: Vec<u32>,
    /// Each type parameter's fresh lifetimes, (first, how many), if it
    /// occurs in the signature.
    pub params: Vec<Option<(u32, u32)>>,
}

pub fn has_param(tcx: &Tcx, t: TyId) -> bool {
    match tcx.kind(t) {
        TyKind::Param(_) => true,
        TyKind::Ref(_, x) | TyKind::RawPtr(_, x) | TyKind::Array(x, _) | TyKind::Slice(x) => has_param(tcx, *x),
        TyKind::Tuple(ts) | TyKind::Adt(_, ts) | TyKind::Closure(_, ts) => ts.iter().any(|&x| has_param(tcx, x)),
        _ => false,
    }
}

/// `t` with `Param(n)` replaced by `args[n]`, as `Tcx::subst`, if that
/// type is interned (borrowck can't intern one).
fn subst_ro(tcx: &Tcx, t: TyId, args: &[TyId]) -> Option<TyId> {
    let all = |ts: &[TyId]| ts.iter().map(|&x| subst_ro(tcx, x, args)).collect::<Option<Vec<TyId>>>();
    let k = match tcx.kind(t) {
        TyKind::Param(n) => return args.get(*n as usize).copied(),
        TyKind::Tuple(ts) => TyKind::Tuple(all(ts)?),
        TyKind::Ref(m, x) => TyKind::Ref(*m, subst_ro(tcx, *x, args)?),
        TyKind::RawPtr(m, x) => TyKind::RawPtr(*m, subst_ro(tcx, *x, args)?),
        TyKind::Array(x, n) => TyKind::Array(subst_ro(tcx, *x, args)?, *n),
        TyKind::Slice(x) => TyKind::Slice(subst_ro(tcx, *x, args)?),
        TyKind::Adt(a, ts) => TyKind::Adt(*a, all(ts)?),
        TyKind::FnDef(f, ts) => TyKind::FnDef(*f, all(ts)?),
        TyKind::FnPtr(ps, r) => TyKind::FnPtr(all(ps)?, subst_ro(tcx, *r, args)?),
        TyKind::Closure(c, ts) => TyKind::Closure(*c, all(ts)?),
        _ => return Some(t),
    };
    tcx.lookup(&k)
}

/// The ADT slot (None: 'static) of each slot of field type `t` with
/// `args` substituted, in slot order: a slot of the declared type is the
/// lifetime `ls` names for it (`idx` counts them), `Param(k)` argument k's
/// slots (after the ADT's `lt` lifetimes and the earlier arguments').
fn field_slots(tcx: &Tcx, t: TyId, args: &[TyId], ls: &[u32], lt: u32, idx: &mut usize, out: &mut Vec<Option<u32>>) {
    match tcx.kind(t) {
        TyKind::Param(k) => {
            let k = (*k as usize).min(args.len());
            let start = lt + args[..k].iter().map(|&x| nregions(tcx, x)).sum::<u32>();
            let n = args.get(k).map_or(0, |&x| nregions(tcx, x));
            out.extend((start..start + n).map(Some));
        }
        TyKind::Ref(_, x) => {
            let l = ls.get(*idx).copied().unwrap_or(0);
            *idx += 1;
            out.push(if l > 0 { Some(l - 1) } else { None });
            field_slots(tcx, *x, args, ls, lt, idx, out);
        }
        TyKind::Dyn(..) => {
            let l = ls.get(*idx).copied().unwrap_or(0);
            *idx += 1;
            out.push(if l > 0 { Some(l - 1) } else { None });
        }
        TyKind::RawPtr(_, x) | TyKind::Array(x, _) | TyKind::Slice(x) => field_slots(tcx, *x, args, ls, lt, idx, out),
        TyKind::Tuple(ts) => {
            for &x in ts {
                field_slots(tcx, x, args, ls, lt, idx, out);
            }
        }
        TyKind::Adt(b, ts) => {
            for _ in 0..lifetimes(tcx, *b) {
                let l = ls.get(*idx).copied().unwrap_or(0);
                *idx += 1;
                out.push(if l > 0 { Some(l - 1) } else { None });
            }
            for &x in ts {
                field_slots(tcx, x, args, ls, lt, idx, out);
            }
        }
        _ => {}
    }
}

/// `field_run` over ADT slots: none or all 'static, a run from slot l, or
/// anything else.
fn slot_run(slots: &[Option<u32>]) -> Run {
    match slots.first() {
        None => Run::Static,
        Some(None) if slots.iter().all(|s| s.is_none()) => Run::Static,
        Some(&Some(l)) if slots.iter().enumerate().all(|(i, &x)| x == Some(l + i as u32)) => Run::From(l),
        _ => Run::Mixed,
    }
}

/// Whether `args` are `Param(0), Param(1), ...`: substituting them
/// changes nothing.
fn identity(tcx: &Tcx, args: &[TyId]) -> bool {
    args.iter().enumerate().all(|(i, &x)| matches!(tcx.kind(x), TyKind::Param(j) if *j as usize == i))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Src {
    /// Slot `i` is region `base + i`.
    Vars(u32),
    Static,
    /// Slot `i` is `pool[start + i]`.
    Pool(u32),
    /// Regions borrowck can't place (a field whose lifetimes aren't one
    /// run of its ADT's): NONE, so constraints on them are dropped.
    Unknown,
}

/// A type whose region slots start at slot `off` of `src`.
#[derive(Clone, Copy, Debug)]
pub struct Rty {
    pub ty: TyId,
    pub src: Src,
    pub off: u32,
}

impl Rty {
    pub fn region(&self, pool: &[u32], i: u32) -> u32 {
        match self.src {
            Src::Vars(b) => b + self.off + i,
            Src::Static => STATIC,
            Src::Pool(s) => pool[(s + self.off + i) as usize],
            Src::Unknown => NONE,
        }
    }
    fn at(&self, ty: TyId, off: u32) -> Rty {
        Rty { ty, src: self.src, off }
    }
}

/// A place's type, and the variant a `Downcast` selected.
#[derive(Clone, Copy, Debug)]
pub struct PlaceTy {
    pub r: Rty,
    pub variant: Option<u32>,
}

/// One projection step. None when borrowck can't tell the type (a field
/// type with generic parameters other than a bare `T`): callers are then
/// permissive.
pub fn project(tcx: &Tcx, pt: PlaceTy, p: Proj) -> Option<PlaceTy> {
    project_in(tcx, None, pt, p)
}

/// `project`, given the region pool: a field whose slots aren't one run of
/// its ADT's (`&'a T<'a>`, `&'a mut &'a T`: slots a, a) gets a pool entry
/// naming each slot's region, where `project` alone has Src::Unknown.
pub fn project_in(tcx: &Tcx, pool: Option<&mut Vec<u32>>, pt: PlaceTy, p: Proj) -> Option<PlaceTy> {
    let r = pt.r;
    // A field's slots as the parent's (None: 'static), in a pool entry.
    let mapped = |ty: TyId, slots: &mut dyn Iterator<Item = Option<u32>>| match pool {
        Some(pool) => {
            let start = pool.len() as u32;
            for s in slots {
                let x = match s {
                    Some(i) => r.region(pool, i),
                    None => STATIC,
                };
                pool.push(x);
            }
            Rty { ty, src: Src::Pool(start), off: 0 }
        }
        None => Rty { ty, src: Src::Unknown, off: 0 },
    };
    match (p, tcx.kind(r.ty)) {
        (Proj::Deref, TyKind::Ref(_, x)) => Some(PlaceTy { r: r.at(*x, r.off + 1), variant: None }),
        (Proj::Deref, TyKind::RawPtr(_, x)) => Some(PlaceTy { r: r.at(*x, r.off), variant: None }),
        // A Box's contents (M5 5b): owned, its argument's slots (Box has
        // no lifetimes of its own).
        (Proj::Deref, TyKind::Adt(a, ts)) if tcx.lang.boxed == Some(*a) && ts.len() == 1 => {
            Some(PlaceTy { r: r.at(ts[0], r.off), variant: None })
        }
        (Proj::Index(_) | Proj::ConstIndex { .. }, TyKind::Array(x, _) | TyKind::Slice(x)) => {
            Some(PlaceTy { r: r.at(*x, r.off), variant: None })
        }
        // `[T; to - from]` or `[T]`: borrowck keeps the base's type, which
        // has the same element, so the same regions, Copy-ness and drop
        // (an array's length matters to none of them).
        (Proj::Subslice { .. }, TyKind::Array(..) | TyKind::Slice(_)) => Some(PlaceTy { r, variant: None }),
        (Proj::Downcast(v), TyKind::Adt(..)) => Some(PlaceTy { r, variant: Some(v) }),
        // A closure's environment: the tuple of its upvars.
        (Proj::Field(n), TyKind::Closure(c, args)) => {
            let ts = upvar_tys(tcx, *c, args)?;
            let n = n as usize;
            let x = *ts.get(n)?;
            let off = r.off + ts[..n].iter().map(|&x| nregions(tcx, x)).sum::<u32>();
            Some(PlaceTy { r: r.at(x, off), variant: None })
        }
        (Proj::Field(n), TyKind::Tuple(ts)) => {
            let ts = ts.as_slice();
            let n = n as usize;
            if n >= ts.len() {
                return None;
            }
            let off = r.off + ts[..n].iter().map(|&x| nregions(tcx, x)).sum::<u32>();
            Some(PlaceTy { r: r.at(ts[n], off), variant: None })
        }
        (Proj::Field(n), TyKind::Adt(a, args)) => {
            let v = pt.variant.unwrap_or(0) as usize;
            let fty = tcx.adt(*a).variants.get(v)?.fields.get(n as usize)?.ty;
            let lt = lifetimes(tcx, *a);
            if let TyKind::Param(k) = tcx.kind(fty) {
                let k = *k as usize;
                let arg = *args.get(k)?;
                let off = r.off + lt + args[..k].iter().map(|&x| nregions(tcx, x)).sum::<u32>();
                Some(PlaceTy { r: r.at(arg, off), variant: None })
            } else if has_param(tcx, fty) && !identity(tcx, args) {
                // The field's type with `args` substituted (interned by
                // sema if the body has a place of it; None: give up), and
                // where its slots are among the ADT's: the declared
                // type's own slots name the ADT's lifetimes, a `Param(k)`
                // brings argument k's slots.
                let sty = subst_ro(tcx, fty, args)?;
                let ls: &[u32] = if lt > 0 { tcx.adt_regions(*a)?.fields.get(v)?.get(n as usize)? } else { &[] };
                let mut slots = Vec::new();
                field_slots(tcx, fty, args, ls, lt, &mut 0, &mut slots);
                let r = match slot_run(&slots) {
                    Run::Static => Rty { ty: sty, src: Src::Static, off: 0 },
                    Run::From(l) => r.at(sty, r.off + l),
                    Run::Mixed => mapped(sty, &mut slots.iter().copied()),
                };
                Some(PlaceTy { r, variant: None })
            } else if lt == 0 {
                // (With `args` the ADT's own parameters, as in its methods
                // (`self.ptr` in `impl<T> Box<T>`), the field's type is
                // its declared one.)
                Some(PlaceTy { r: Rty { ty: fty, src: Src::Static, off: 0 }, variant: None })
            } else {
                // The field's slots name the ADT's lifetimes (its first
                // slots): one run of them is the ADT's own slots from there.
                let ls = tcx.adt_regions(*a)?.fields.get(v)?.get(n as usize)?;
                let r = match field_run(ls) {
                    Run::Static => Rty { ty: fty, src: Src::Static, off: 0 },
                    Run::From(l) => r.at(fty, r.off + l - 1),
                    Run::Mixed => mapped(fty, &mut ls.iter().map(|&l| if l > 0 && l != u32::MAX { Some(l - 1) } else { None })),
                };
                Some(PlaceTy { r, variant: None })
            }
        }
        _ => None,
    }
}

/// `place_ty`, given the region pool (`project_in`).
pub fn place_ty_in(tcx: &Tcx, pool: &mut Vec<u32>, base: Rty, proj: &[Proj]) -> Option<PlaceTy> {
    let mut pt = PlaceTy { r: base, variant: None };
    for &p in proj {
        pt = project_in(tcx, Some(&mut *pool), pt, p)?;
    }
    Some(pt)
}

pub fn place_ty(tcx: &Tcx, base: Rty, proj: &[Proj]) -> Option<PlaceTy> {
    let mut pt = PlaceTy { r: base, variant: None };
    for &p in proj {
        pt = project(tcx, pt, p)?;
    }
    Some(pt)
}

/// The kind of reference (or pointer) dereferenced by each `Deref` in
/// `proj`, from the innermost out, stopping early on an unknown type.
pub fn deref_kinds(tcx: &Tcx, base: Rty, proj: &[Proj], mut f: impl FnMut(usize, &TyKind, &PlaceTy) -> bool) {
    let mut pt = PlaceTy { r: base, variant: None };
    for (i, &p) in proj.iter().enumerate() {
        // A Box's deref is ownership, not a pointer: not reported.
        if p == Proj::Deref && !is_box(tcx, pt.r.ty) && !f(i, tcx.kind(pt.r.ty), &pt) {
            return;
        }
        match project(tcx, pt, p) {
            Some(n) => pt = n,
            None => return,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Variance {
    Co,
    Inv,
}

/// The variance of a lifetime parameter, as rustc computes it from the
/// fields: bivariant (not in any field's slots: unconstrained),
/// covariant, contravariant or invariant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Var {
    Bi,
    Co,
    Contra,
    Inv,
}

impl Var {
    /// The variance of a use with variance `v` inside a context `self`.
    pub fn xform(self, v: Var) -> Var {
        match (self, v) {
            (_, Var::Bi) | (Var::Bi, _) => Var::Bi,
            (Var::Co, v) => v,
            (Var::Contra, Var::Co) => Var::Contra,
            (Var::Contra, Var::Contra) => Var::Co,
            (Var::Contra, Var::Inv) | (Var::Inv, _) => Var::Inv,
        }
    }
    fn join(self, v: Var) -> Var {
        match (self, v) {
            (a, b) if a == b => a,
            (Var::Bi, x) | (x, Var::Bi) => x,
            _ => Var::Inv,
        }
    }
}

/// The variances of the lifetime parameters of every ADT that has them
/// (`Tcx::adt_regions` order), by a fixed point over the fields' region
/// slots: a reference's own region is covariant and its pointee invariant
/// under `&mut` (and `*mut`); an ADT's lifetimes compose with its own
/// variances; type arguments count as covariant (Option, Box and Vec are;
/// user generics come with M5). A lifetime only in fn pointer types has no
/// slot, so it stays bivariant: unconstrained, the permissive side.
pub struct AdtVariance(Vec<Vec<Var>>);

impl AdtVariance {
    pub fn compute(tcx: &Tcx) -> AdtVariance {
        let ars = &tcx.adt_regions;
        let mut var = AdtVariance(ars.iter().map(|r| alloc::vec![Var::Bi; r.count as usize]).collect());
        if ars.is_empty() {
            return var;
        }
        let mut uses: Vec<(u32, Var)> = Vec::new();
        loop {
            let mut changed = false;
            for (k, ar) in ars.iter().enumerate() {
                for (vi, variant) in tcx.adt(ar.adt).variants.iter().enumerate() {
                    for (fi, f) in variant.fields.iter().enumerate() {
                        let Some(slots) = ar.fields.get(vi).and_then(|x| x.get(fi)) else {
                            continue;
                        };
                        uses.clear();
                        var.walk(tcx, f.ty, Var::Co, slots, &mut 0, &mut |l, w| uses.push((l, w)));
                        for &(l, w) in &uses {
                            let Some(cur) = var.0[k].get_mut((l as usize).wrapping_sub(1)) else {
                                continue; // 'static, or out of range
                            };
                            let j = cur.join(w);
                            if j != *cur {
                                *cur = j;
                                changed = true;
                            }
                        }
                    }
                }
            }
            if !changed {
                return var;
            }
        }
    }

    /// The variance of lifetime `i` (0-based) of ADT `a`.
    pub fn of(&self, tcx: &Tcx, a: crate::ty::AdtId, i: u32) -> Var {
        match tcx.adt_regions.binary_search_by_key(&a.0, |r| r.adt.0) {
            Ok(k) => self.0.get(k).and_then(|x| x.get(i as usize)).copied().unwrap_or(Var::Co),
            Err(_) => Var::Co,
        }
    }

    /// Each slot of `t` (from `slots`, its lifetimes) with its variance.
    fn walk(&self, tcx: &Tcx, t: TyId, ctx: Var, slots: &[u32], idx: &mut usize, f: &mut impl FnMut(u32, Var)) {
        match tcx.kind(t) {
            TyKind::Ref(m, x) => {
                if let Some(&l) = slots.get(*idx) {
                    f(l, ctx);
                }
                *idx += 1;
                let inner = if *m == Mutbl::Mut { ctx.xform(Var::Inv) } else { ctx };
                self.walk(tcx, *x, inner, slots, idx, f);
            }
            TyKind::RawPtr(m, x) => {
                let inner = if *m == Mutbl::Mut { ctx.xform(Var::Inv) } else { ctx };
                self.walk(tcx, *x, inner, slots, idx, f);
            }
            TyKind::Array(x, _) | TyKind::Slice(x) => self.walk(tcx, *x, ctx, slots, idx, f),
            TyKind::Tuple(ts) => {
                for &x in ts {
                    self.walk(tcx, x, ctx, slots, idx, f);
                }
            }
            TyKind::Dyn(..) => {
                if let Some(&l) = slots.get(*idx) {
                    f(l, ctx);
                }
                *idx += 1;
            }
            TyKind::Adt(b, args) => {
                for j in 0..lifetimes(tcx, *b) {
                    if let Some(&l) = slots.get(*idx) {
                        f(l, ctx.xform(self.of(tcx, *b, j)));
                    }
                    *idx += 1;
                }
                for &x in args {
                    self.walk(tcx, x, ctx, slots, idx, f);
                }
            }
            _ => {}
        }
    }
}

/// Relate `a <: b`: for each pair of corresponding region slots push
/// `(sup, sub)` constraints (`sup: sub`, sup outlives sub). Where the two
/// types differ structurally (casts, sema's own conventions), the walk
/// stops, adding nothing: permissive.
pub fn relate(tcx: &Tcx, pool: &[u32], var: &AdtVariance, a: Rty, b: Rty, v: Variance, out: &mut impl FnMut(u32, u32)) {
    let (ka, kb) = (tcx.kind(a.ty), tcx.kind(b.ty));
    match (ka, kb) {
        (TyKind::Ref(ma, xa), TyKind::Ref(mb, xb)) => {
            let (ra, rb) = (a.region(pool, 0), b.region(pool, 0));
            outlives(ra, rb, out);
            if v == Variance::Inv {
                outlives(rb, ra, out);
            }
            let inner = if *ma == Mutbl::Mut || *mb == Mutbl::Mut { Variance::Inv } else { v };
            relate(tcx, pool, var, a.at(*xa, a.off + 1), b.at(*xb, b.off + 1), inner, out);
        }
        (TyKind::RawPtr(m, xa), TyKind::RawPtr(_, xb)) => {
            let inner = if *m == Mutbl::Mut { Variance::Inv } else { v };
            relate(tcx, pool, var, a.at(*xa, a.off), b.at(*xb, b.off), inner, out);
        }
        (TyKind::Array(xa, _) | TyKind::Slice(xa), TyKind::Array(xb, _) | TyKind::Slice(xb)) => {
            relate(tcx, pool, var, a.at(*xa, a.off), b.at(*xb, b.off), v, out);
        }
        (TyKind::Tuple(ta), TyKind::Tuple(tb)) | (TyKind::Adt(_, ta), TyKind::Adt(_, tb)) => {
            if ta.len() != tb.len() || matches!((ka, kb), (TyKind::Adt(x, _), TyKind::Adt(y, _)) if x != y) {
                return;
            }
            // An ADT's lifetimes (its first slots) by their variance, from
            // its fields; its type arguments covariant (plan 5.2 item 2).
            let lt = if let TyKind::Adt(x, _) = ka { lifetimes(tcx, *x) } else { 0 };
            for i in 0..lt {
                let TyKind::Adt(x, _) = ka else { break };
                let (ra, rb) = (a.region(pool, i), b.region(pool, i));
                let w = if v == Variance::Inv { Var::Co.xform(Var::Inv) } else { Var::Co };
                match w.xform(var.of(tcx, *x, i)) {
                    Var::Bi => {}
                    Var::Co => outlives(ra, rb, out),
                    Var::Contra => outlives(rb, ra, out),
                    Var::Inv => {
                        outlives(ra, rb, out);
                        outlives(rb, ra, out);
                    }
                }
            }
            let (mut oa, mut ob) = (a.off + lt, b.off + lt);
            for (&xa, &xb) in ta.iter().zip(tb.iter()) {
                relate(tcx, pool, var, a.at(xa, oa), b.at(xb, ob), v, out);
                oa += nregions(tcx, xa);
                ob += nregions(tcx, xb);
            }
        }
        // The object lifetime: covariant (as a reference's own region).
        (TyKind::Dyn(..), TyKind::Dyn(..)) => {
            let (ra, rb) = (a.region(pool, 0), b.region(pool, 0));
            outlives(ra, rb, out);
            if v == Variance::Inv {
                outlives(rb, ra, out);
            }
        }
        // One closure type: its upvars, as a tuple's (rustc relates a
        // closure's arguments invariantly; borrowck relates its upvars by
        // `v`, the permissive side, docs/rsc-m6-closures-borrowck.md 4.1).
        (TyKind::Closure(x, xa), TyKind::Closure(y, xb)) if x == y => {
            let (Some(ta), Some(tb)) = (upvar_tys(tcx, *x, xa), upvar_tys(tcx, *y, xb)) else { return };
            let (mut oa, mut ob) = (a.off, b.off);
            for (&xa, &xb) in ta.iter().zip(tb.iter()) {
                relate(tcx, pool, var, a.at(xa, oa), b.at(xb, ob), v, out);
                oa += nregions(tcx, xa);
                ob += nregions(tcx, xb);
            }
        }
        _ => {}
    }
}

#[inline(always)]
fn outlives(sup: u32, sub: u32, out: &mut impl FnMut(u32, u32)) {
    if sup != sub && sup != STATIC && sup != NONE && sub != NONE {
        out(sup, sub);
    }
}

/// Push every region slot of `t` to `f`.
pub fn each_region(tcx: &Tcx, pool: &[u32], t: Rty, f: &mut impl FnMut(u32)) {
    for i in 0..nregions(tcx, t.ty) {
        let r = t.region(pool, i);
        if r != NONE {
            f(r);
        }
    }
}

enum Run {
    /// No slots, or all `'static`.
    Static,
    /// Lifetimes l, l + 1, ...
    From(u32),
    Mixed,
}

fn field_run(ls: &[u32]) -> Run {
    match ls.first() {
        None => Run::Static,
        Some(0) if ls.iter().all(|&l| l == 0) => Run::Static,
        Some(&l) if l > 0 && ls.iter().enumerate().all(|(i, &x)| x == l + i as u32) => Run::From(l),
        _ => Run::Mixed,
    }
}

/// How deep an access goes (rustc's `AccessDepth`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Depth {
    /// Writes the place itself, not what it points to (assignment,
    /// StorageDead).
    Shallow,
    /// The length of an array: disjoint from every element.
    ShallowLen,
    Deep,
    Drop,
}

/// Whether an access of `access` at `depth` overlaps a loan of `borrow`
/// (plan 5.2 item 6). Distinct fields and variants are disjoint, except two
/// fields of a union (`union_at(i)`: the place under the projections `..i`
/// is one), which are one place (G213, rustc's place_element_conflict: an
/// arbitrary overlap, a conflict); two indexes always overlap.
pub fn conflicts(borrow: &Place, access: &Place, depth: Depth, union_at: &dyn Fn(usize) -> bool) -> bool {
    if borrow.local != access.local {
        return false;
    }
    let (b, a) = (&borrow.proj, &access.proj);
    let n = b.len().min(a.len());
    for i in 0..n {
        match (b[i], a[i]) {
            (Proj::Deref, Proj::Deref) | (Proj::Index(_), Proj::Index(_)) => {}
            // An index may be any element: it overlaps a constant one.
            (Proj::Index(_), Proj::ConstIndex { .. }) | (Proj::ConstIndex { .. }, Proj::Index(_)) => {}
            (Proj::ConstIndex { .. }, Proj::ConstIndex { .. }) => {
                if const_index_disjoint(b[i], a[i]) {
                    return false;
                }
            }
            (Proj::Index(_), Proj::Subslice { .. }) | (Proj::Subslice { .. }, Proj::Index(_)) => {}
            (c @ Proj::ConstIndex { .. }, r @ Proj::Subslice { .. }) | (r @ Proj::Subslice { .. }, c @ Proj::ConstIndex { .. }) => {
                if outside_subslice(c, r) {
                    return false;
                }
            }
            (Proj::Subslice { from: f1, to: t1, from_end: false }, Proj::Subslice { from: f2, to: t2, from_end: false }) => {
                if f1.max(f2) >= t1.min(t2) {
                    return false;
                }
            }
            // Of a slice: the ranges depend on its length.
            (Proj::Subslice { .. }, Proj::Subslice { .. }) => {}
            (Proj::Field(x), Proj::Field(y)) if x != y => return union_at(i),
            (Proj::Field(_), Proj::Field(_)) => {}
            (Proj::Downcast(x), Proj::Downcast(y)) => {
                if x != y {
                    return false;
                }
            }
            _ => return false,
        }
    }
    if b.len() > a.len() {
        if depth == Depth::ShallowLen {
            return false;
        }
        for &p in &b[a.len()..] {
            // A shallow access, StorageDead or drop doesn't reach behind a
            // deref here (no types: a Box's contents, which a drop does
            // reach, are the loans checker's, through `Loan::owned`).
            if p == Proj::Deref && matches!(depth, Depth::Shallow | Depth::Drop) {
                return false;
            }
        }
    }
    true
}

/// Whether two constant indexes into one array or slice name different
/// elements of every array or slice both patterns matched (rustc's
/// `place_projection_conflict` for `ConstantIndex`). Counted from the same
/// end they differ when their offsets do; from opposite ends, the slice is
/// at least the larger `min_length` long, and the elements may coincide only
/// if the one from the start reaches the one from the end.
fn const_index_disjoint(x: Proj, y: Proj) -> bool {
    let (
        Proj::ConstIndex { offset: o1, min_length: m1, from_end: e1 },
        Proj::ConstIndex { offset: o2, min_length: m2, from_end: e2 },
    ) = (x, y)
    else {
        return false;
    };
    if e1 == e2 {
        return o1 != o2;
    }
    let (begin, end) = if e1 { (o2, o1) } else { (o1, o2) };
    let min_length = m1.max(m2);
    // From the end, element `len - end`; it is at least `min_length - end`.
    begin < min_length.saturating_sub(end)
}

/// Whether constant index `c` names an element outside subslice `r`
/// (rustc's `place_projection_conflict`). On an array both count from the
/// start: `r` is `from..to`. On a slice `r` is `from..len - to`: an index
/// from the start is outside it when below `from`, one from the end
/// (element `len - offset`) when `offset <= to`. An index from the end
/// against an array's subslice, which MIR never builds (array patterns
/// index from the start), is taken to overlap.
fn outside_subslice(c: Proj, r: Proj) -> bool {
    let (Proj::ConstIndex { offset, from_end: ce, .. }, Proj::Subslice { from, to, from_end: re }) = (c, r) else {
        return false;
    };
    match (ce, re) {
        (false, false) => !(from..to).contains(&offset),
        (false, true) => offset < from,
        (true, true) => offset <= to,
        (true, false) => false,
    }
}

/// Assigning `assigned` overwrites what a loan of `borrow` borrowed: the
/// loan can be forgotten (rustc's `kill_borrows_on_place`, with indexes
/// assumed distinct).
pub fn overwrites(borrow: &Place, assigned: &Place) -> bool {
    if borrow.local != assigned.local {
        return false;
    }
    if assigned.proj.is_empty() {
        return true;
    }
    for (x, y) in borrow.proj.iter().zip(assigned.proj.iter()) {
        match (x, y) {
            (Proj::Deref, Proj::Deref) => {}
            (Proj::Field(a), Proj::Field(b)) | (Proj::Downcast(a), Proj::Downcast(b)) if a == b => {}
            (x @ (Proj::ConstIndex { .. } | Proj::Subslice { .. }), y) if x == y => {}
            _ => return false,
        }
    }
    true
}

/// Whether a place may be mutated (E0596/E0594). User locals and arguments
/// carry `mutable` (`let mut x`, `mut x: T`); temporaries and the return
/// place are always mutable.
pub fn is_mutable(tcx: &Tcx, body: &Body, base: Rty, place: &Place) -> bool {
    // Through `&` (or `*const`) a place is immutable; through `&mut` it is
    // mutable whatever its binding is, unless a `&` further out blocks it;
    // `*mut` makes everything inside it mutable (rustc's `is_mutable`).
    let mut any_deref = false;
    let mut blocked = false;
    let mut pt = PlaceTy { r: base, variant: None };
    for &p in &place.proj {
        // A Box's contents are as mutable as the Box.
        if p == Proj::Deref && !is_box(tcx, pt.r.ty) {
            any_deref = true;
            match tcx.kind(pt.r.ty) {
                TyKind::Ref(Mutbl::Mut, _) => {}
                TyKind::RawPtr(Mutbl::Mut, _) => blocked = false,
                TyKind::Ref(Mutbl::Not, _) | TyKind::RawPtr(Mutbl::Not, _) => blocked = true,
                _ => return true,
            }
        }
        match project(tcx, pt, p) {
            Some(n) => pt = n,
            None => return true,
        }
    }
    if any_deref {
        !blocked
    } else {
        root_mutable(body, place.local)
    }
}

pub fn root_mutable(body: &Body, l: Local) -> bool {
    let d = body.local(l);
    !(matches!(d.kind, crate::ir::LocalKind::User | crate::ir::LocalKind::Arg) && !d.mutable)
}

/// How a part of a dropped value matters to its drop (rustc's dropck).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Seen {
    /// Not dropped (behind a reference or a raw pointer).
    No,
    /// Owned: dropped if its type has drop code that can see it.
    Owned,
    /// Inside a value whose `Drop` impl can see everything: every region.
    All,
}

/// Where the region positions of the type being walked are: the dropped
/// value's own slots (`Pos(base)`), or a field's declared type, whose
/// positions name its ADT's lifetimes (`ls`, 1-based, 0 for 'static),
/// which are the slots `lts` (None: 'static).
#[derive(Clone, Copy)]
enum Slots<'e> {
    Pos(u32),
    Field(&'e [u32], &'e [Option<u32>]),
}

/// A type's parameters while walking a field's declared type: `Param(k)`
/// is `params[k]`, a type walked in its own environment from position
/// `start`.
struct DEnv<'e> {
    slots: Slots<'e>,
    params: &'e [(TyId, &'e DEnv<'e>, u32)],
}

impl DEnv<'_> {
    fn slot(&self, p: u32) -> Option<u32> {
        match self.slots {
            Slots::Pos(b) => Some(b + p),
            Slots::Field(ls, lts) => match ls.get(p as usize) {
                Some(&l) if l > 0 => lts.get(l as usize - 1).copied().flatten(),
                _ => None,
            },
        }
    }
}

/// Whether an ADT's `Drop` impl is `#[may_dangle]` over its type
/// parameters: std-lite's (`Box`, `Vec`), as std's.
fn may_dangle(tcx: &Tcx, a: crate::ty::AdtId) -> bool {
    let d = tcx.adt(a);
    d.file.0 != 0 && tcx.files.get(d.file.0 as usize).is_some_and(|f| f.name.starts_with("std/"))
}

/// The slots of a value of type `t` (0..nregions(t)) that its drop can
/// see, so must be live wherever the value is dropped later (rustc's
/// dropck outlives constraints): every region of a value whose type has a
/// `Drop` impl (`#[may_dangle]` ones: only what their parameters' own drops
/// see), through fields, elements and type arguments of types without
/// one; never what is behind a reference. Too deep (`depth`) or not
/// followed: left out, which can only miss an error.
pub fn drop_slots(tcx: &Tcx, t: TyId, out: &mut Vec<u32>) {
    let env = DEnv { slots: Slots::Pos(0), params: &[] };
    walk_drop(tcx, t, &env, &mut 0, Seen::Owned, 6, out);
    // Through the shared u64 heapsort: core's u32 sort_unstable would be
    // ~2.5 KiB of board text for this one caller.
    let mut k: Vec<u64> = out.iter().map(|&x| x as u64).collect();
    crate::util::sort_u64(&mut k);
    out.clear();
    out.extend(k.iter().map(|&x| x as u32));
    out.dedup();
}

fn walk_drop(tcx: &Tcx, t: TyId, env: &DEnv, pos: &mut u32, seen: Seen, depth: u32, out: &mut Vec<u32>) {
    let inner = if seen == Seen::All { Seen::All } else { Seen::No };
    match tcx.kind(t) {
        TyKind::Ref(_, x) => {
            if seen == Seen::All {
                out.extend(env.slot(*pos));
            }
            *pos += 1;
            walk_drop(tcx, *x, env, pos, inner, depth, out);
        }
        TyKind::RawPtr(_, x) => walk_drop(tcx, *x, env, pos, inner, depth, out),
        // An owned dyn's drop (a Box<dyn>'s, through the vtable) can see
        // its object lifetime.
        TyKind::Dyn(..) => {
            if seen != Seen::No {
                out.extend(env.slot(*pos));
            }
            *pos += 1;
        }
        TyKind::Array(x, _) | TyKind::Slice(x) => walk_drop(tcx, *x, env, pos, seen, depth, out),
        TyKind::Tuple(ts) => {
            for &x in ts {
                walk_drop(tcx, x, env, pos, seen, depth, out);
            }
        }
        // No Drop impl: its drop is its upvars' (a by-value capture's),
        // as a tuple's. Types not found: their slots skipped (a miss).
        TyKind::Closure(c, args) => match upvar_tys(tcx, *c, args) {
            Some(ts) => {
                for x in ts {
                    walk_drop(tcx, x, env, pos, seen, depth, out);
                }
            }
            None => *pos += nregions(tcx, t),
        },
        TyKind::Param(k) => {
            if let Some(&(pt, penv, start)) = env.params.get(*k as usize) {
                walk_drop(tcx, pt, penv, &mut start.clone(), seen, depth, out);
            }
        }
        TyKind::Adt(b, args) => {
            let lb = lifetimes(tcx, *b);
            let first = *pos;
            *pos += lb;
            let mut starts = Vec::new();
            for &x in args {
                starts.push(*pos);
                *pos += nregions(tcx, x);
            }
            if seen == Seen::No {
                return;
            }
            let d = tcx.adt(*b);
            if seen == Seen::All || d.has_drop && !may_dangle(tcx, *b) {
                for j in 0..lb {
                    out.extend(env.slot(first + j));
                }
                for (i, &x) in args.iter().enumerate() {
                    walk_drop(tcx, x, env, &mut starts[i].clone(), Seen::All, depth, out);
                }
                return;
            }
            if d.has_drop {
                // #[may_dangle] T: only what T's own drop sees. Its own
                // lifetimes it does see (std's guards and drains:
                // `PeekMut<'a, T>`, `Ref<'b, T>`, `Drain<'a, T>`).
                for j in 0..lb {
                    out.extend(env.slot(first + j));
                }
                for (i, &x) in args.iter().enumerate() {
                    walk_drop(tcx, x, env, &mut starts[i].clone(), Seen::Owned, depth, out);
                }
                return;
            }
            if depth == 0 || tcx.is_copy(t) {
                return;
            }
            // No drop code of its own: what its fields' drops see, with
            // its lifetimes and parameters as here.
            let lts: Vec<Option<u32>> = (0..lb).map(|j| env.slot(first + j)).collect();
            let params: Vec<(TyId, &DEnv, u32)> = args.iter().zip(&starts).map(|(&x, &s)| (x, env, s)).collect();
            let regions = if lb > 0 { tcx.adt_regions(*b) } else { None };
            for (v, var) in d.variants.iter().enumerate() {
                for (n, f) in var.fields.iter().enumerate() {
                    let ls: &[u32] = regions.and_then(|r| r.fields.get(v)).and_then(|fs| fs.get(n)).map_or(&[], |x| &x[..]);
                    let fenv = DEnv { slots: Slots::Field(ls, &lts), params: &params };
                    walk_drop(tcx, f.ty, &fenv, &mut 0, Seen::Owned, depth - 1, out);
                }
            }
        }
        _ => {}
    }
}
