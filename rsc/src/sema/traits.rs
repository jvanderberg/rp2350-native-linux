//! Traits with static dispatch (docs/rsc-m5-sema.md, "Traits").
//!
//! A trait's methods are declared as generic FnDefs: `Param(0)` is Self,
//! `Param(1..=g)` the trait's parameters, then the method's own; a default
//! body is that FnDef's body. An impl's methods are ordinary FnDefs over
//! the impl's parameters (then their own). A call of a trait method is a
//! call of its declaration at `[Self, trait args, method args]`: concrete,
//! it goes to the selected impl's method (or the default body); in a
//! generic body it stays `Callee::Trait` until instantiation.
//!
//! Selection is one-way matching of each impl's self type and trait
//! arguments against the wanted ones, then the impl's own bounds,
//! recursively. Inside a generic body, a `Param` implements what its
//! bounds (and their supertraits) say. These tables are sema's own:
//! nothing after sema sees traits.

use alloc::vec::Vec;

use super::*;

/// Not a trait: the `Copy` bound (in `FnDef::copy_params`), as an
/// obligation.
pub const COPY: u32 = u32::MAX;

/// `Param(HOLE + k)`: a placeholder for an associated type's argument
/// not known yet (a bound's, until its fresh parameter; an impl's
/// inherited one, until its supertrait's impl is known). Never escapes
/// collection.
pub const HOLE: u32 = 0xFFFF_0000;
/// `Param(ALIAS + k)`: type alias k's Def until it is resolved (G21).
pub const ALIAS: u32 = 0xFF00_0000;
/// `Param(OPAQUE + k)`: `Sema::opaques[k]`'s `-> impl Tr` until its fn's
/// body gives its type (G35).
pub const OPAQUE: u32 = 0xFE00_0000;

/// A generic alias's parameter count: its type's highest `Param`, + 1.
pub fn alias_arity(tcx: &Tcx, t: TyId) -> u32 {
    let mut n = 0;
    let mut stack = alloc::vec![t];
    while let Some(x) = stack.pop() {
        match tcx.kind(x) {
            TyKind::Param(p) if *p < ALIAS => n = n.max(p + 1),
            TyKind::Ref(_, y) | TyKind::RawPtr(_, y) | TyKind::Slice(y) | TyKind::Array(y, _) => stack.push(*y),
            TyKind::Adt(_, xs) | TyKind::Tuple(xs) | TyKind::FnDef(_, xs) | TyKind::Closure(_, xs) => stack.extend_from_slice(xs),
            TyKind::FnPtr(xs, r) => {
                stack.extend_from_slice(xs);
                stack.push(*r);
            }
            _ => {}
        }
    }
    n
}

/// Whether `t` mentions a HOLE parameter.
pub fn has_hole(tcx: &Tcx, t: TyId) -> bool {
    any_param(tcx, t, &|n| n >= HOLE)
}

/// Whether `t` mentions a `Param(n)` with `f(n)`.
pub fn any_param(tcx: &Tcx, t: TyId, f: &dyn Fn(u32) -> bool) -> bool {
    match tcx.kind(t) {
        TyKind::Param(n) => f(*n),
        // (a marker length: const parameter n - LENP's, plan 3.9)
        TyKind::Array(x, n) if *n >= crate::ty::LENP => f(*n - crate::ty::LENP) || any_param(tcx, *x, f),
        TyKind::Ref(_, x) | TyKind::RawPtr(_, x) | TyKind::Slice(x) | TyKind::Array(x, _) => any_param(tcx, *x, f),
        TyKind::Adt(_, xs) | TyKind::Tuple(xs) | TyKind::FnDef(_, xs) | TyKind::Closure(_, xs) | TyKind::Dyn(_, xs) => xs.iter().any(|&x| any_param(tcx, x, f)),
        TyKind::FnPtr(xs, r) => any_param(tcx, *r, f) || xs.iter().any(|&x| any_param(tcx, x, f)),
        _ => false,
    }
}

/// Whether `t` has the length of a const parameter in `open` (bit i:
/// parameter i; plan 3.9).
pub fn any_marker(tcx: &Tcx, t: TyId, open: u64) -> bool {
    match tcx.kind(t) {
        TyKind::Array(x, n) => n.checked_sub(crate::ty::LENP).is_some_and(|i| i < 64 && open >> i & 1 != 0) || any_marker(tcx, *x, open),
        TyKind::Ref(_, x) | TyKind::RawPtr(_, x) | TyKind::Slice(x) => any_marker(tcx, *x, open),
        TyKind::Adt(_, xs) | TyKind::Tuple(xs) => xs.iter().any(|&x| any_marker(tcx, x, open)),
        _ => false,
    }
}

/// `ty: Trait<args>`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bound {
    pub ty: TyId,
    pub tr: u32,
    pub args: Vec<TyId>,
}

pub struct TraitItem {
    pub name: Sym,
    /// The declaration (its body, if any, is the default).
    pub decl: FnId,
    pub has_default: bool,
    pub self_kind: SelfKind,
    /// `where Self: Sized`: no vtable slot, no E0038 (contract 3.4.2)
    pub sized: bool,
}

pub struct TraitInfo {
    pub name: Sym,
    /// The trait's own type parameters (Self not counted).
    pub generics: u32,
    pub items: Vec<TraitItem>,
    /// Supertraits, over the trait's parameters (`Param(0)` = Self).
    pub supers: Vec<Bound>,
    /// `Display` or `Debug`.
    pub fmt: Option<FmtTrait>,
    /// Bit i: the trait's parameter i (Self not counted) defaults to Self
    /// (`PartialEq<Rhs = Self>`).
    pub self_defaults: u64,
    /// Its written parameters; the rest of `generics` are its associated
    /// types (`assoc`, in order: its own, then its supertraits'), each a
    /// trait parameter internally (`Deref<Target>`): an impl's `type
    /// Target = X` is that argument, a bound `T: Deref` gets a fresh
    /// parameter of the item for it, and `T::Target` names it.
    pub declared: u32,
    pub assoc: Vec<Sym>,
    /// How many of `assoc` are its own (an impl gives them; the rest are
    /// its supertraits', from their impls).
    pub own_assoc: u32,
    pub file: FileId,
    pub sp: Sp,
}

pub struct ImplInfo {
    pub tr: u32,
    /// Over the impl's parameters `Param(0..generics)`.
    pub trait_args: Vec<TyId>,
    pub self_ty: TyId,
    pub generics: u32,
    pub copy_params: u64,
    /// G208: the parameters written `?Sized` (rustc's implicit `Sized`
    /// on the rest: a bare-parameter self type isn't a `dyn`).
    pub unsized_ok: u64,
    pub bounds: Vec<Bound>,
    /// By trait item: the impl's method (None: the default).
    pub methods: Vec<Option<FnId>>,
    pub file: FileId,
    pub sp: Sp,
}

/// How `ty: Trait<args>` holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Sel {
    /// By impl `i`, at these impl arguments.
    Impl(u32, Vec<TyId>),
    /// By a bound of the generic body.
    Bound,
    /// Compiler-known (Display/Debug of primitives, derived Debug).
    Builtin,
}

/// `b: From<a>` for scalars, as core's lossless conversions: a wider
/// integer of the same signedness or a wider signed one; usize from u8,
/// u16; isize from u8, i8, i16; an integer from bool; u32, u64 from char;
/// char from u8; f64 from f32 and integers to 32 bits, f32 to 16.
pub fn lossless(tcx: &Tcx, a: TyId, b: TyId) -> bool {
    use crate::ty::{FloatTy, IntTy::*};
    match (tcx.kind(a), tcx.kind(b)) {
        (TyKind::Int(x), TyKind::Int(y)) => match (*x, *y) {
            (Usize | Isize, _) => false,
            (x, Usize) => matches!(x, U8 | U16),
            (x, Isize) => matches!(x, U8 | I8 | I16),
            (x, y) => y.size() > x.size() && (y.signed() || !x.signed()),
        },
        (TyKind::Bool, TyKind::Int(_)) => true,
        (TyKind::Char, TyKind::Int(y)) => matches!(y, U32 | U64),
        (TyKind::Int(U8), TyKind::Char) => true,
        (TyKind::Float(FloatTy::F32), TyKind::Float(FloatTy::F64)) => true,
        (TyKind::Int(x), TyKind::Float(f)) => !matches!(x, Usize | Isize) && x.size() <= if *f == FloatTy::F64 { 4 } else { 2 },
        _ => false,
    }
}

/// One-way matching: binds `pat`'s `Param(n)` (n < binds.len()) so that
/// `pat` becomes `t`.
pub fn match_ty(tcx: &Tcx, pat: TyId, t: TyId, binds: &mut [Option<TyId>]) -> bool {
    if let TyKind::Param(n) = tcx.kind(pat) {
        let n = *n as usize;
        if n < binds.len() {
            return match binds[n] {
                Some(b) => b == t,
                None => {
                    binds[n] = Some(t);
                    true
                }
            };
        }
    }
    // (not with parameters to bind: `W<Param(0)>` is the impl's own
    // `W<T>` when a generic body asks at its `T`)
    if pat == t && binds.is_empty() {
        return true;
    }
    match (tcx.kind(pat), tcx.kind(t)) {
        (TyKind::Ref(m, x), TyKind::Ref(n, y)) | (TyKind::RawPtr(m, x), TyKind::RawPtr(n, y)) => m == n && match_ty(tcx, *x, *y, binds),
        (TyKind::Array(x, n), TyKind::Array(y, k)) => {
            // const parameter i (plan 3.9): bound to the matched array, its
            // carrier (match_ty can't intern a canonical one)
            let same = match n.checked_sub(crate::ty::LENP).map(|i| i as usize).filter(|&i| i < binds.len()) {
                Some(i) => match binds[i] {
                    Some(c) => matches!(tcx.kind(c), TyKind::Array(_, m) if m == k),
                    None => {
                        binds[i] = Some(t);
                        true
                    }
                },
                None => n == k,
            };
            same && match_ty(tcx, *x, *y, binds)
        }
        (TyKind::Slice(x), TyKind::Slice(y)) => match_ty(tcx, *x, *y, binds),
        (TyKind::Tuple(xs), TyKind::Tuple(ys)) => xs.len() == ys.len() && match_all(tcx, &xs.clone(), &ys.clone(), binds),
        // (G208: and a dyn's arguments, `impl<T> Tr for dyn It<Item = T>`)
        (TyKind::Adt(a, xs), TyKind::Adt(b, ys)) => a == b && match_all(tcx, &xs.clone(), &ys.clone(), binds),
        (TyKind::Dyn(a, xs), TyKind::Dyn(b, ys)) => a == b && match_all(tcx, &xs.clone(), &ys.clone(), binds),
        (TyKind::FnPtr(xs, r), TyKind::FnPtr(ys, s)) => {
            let (r, s) = (*r, *s);
            xs.len() == ys.len() && match_all(tcx, &xs.clone(), &ys.clone(), binds) && match_ty(tcx, r, s, binds)
        }
        _ => pat == t,
    }
}

pub fn match_all(tcx: &Tcx, ps: &[TyId], ts: &[TyId], binds: &mut [Option<TyId>]) -> bool {
    ps.len() == ts.len() && ps.iter().zip(ts.iter()).all(|(&p, &t)| match_ty(tcx, p, t, binds))
}

/// `x` and `y` unified, Param(k) below `b.len()` a variable (excludes'):
/// false only where they can't be equal; a kind it doesn't take apart
/// unifies, binding nothing.
fn uni(tcx: &Tcx, x: TyId, y: TyId, b: &mut [Option<TyId>], d: u32) -> bool {
    if x == y || d > 32 {
        return true;
    }
    for (t, u) in [(x, y), (y, x)] {
        if let TyKind::Param(k) = *tcx.kind(t) {
            if let Some(&s) = b.get(k as usize) {
                return match s {
                    Some(v) => uni(tcx, v, u, b, d + 1),
                    // (G162: the occurs check, so `From<T> for T` and
                    // `From<T> for Option<T>` don't unify)
                    None => {
                        let mut r = u;
                        for _ in 0..32 {
                            match *tcx.kind(r) {
                                TyKind::Param(j) if matches!(b.get(j as usize), Some(Some(_))) => r = b[j as usize].unwrap(),
                                _ => break,
                            }
                        }
                        if matches!(*tcx.kind(r), TyKind::Param(j) if j == k) {
                            return true;
                        }
                        if occurs(tcx, k, r, b, d) {
                            return false;
                        }
                        b[k as usize] = Some(u);
                        true
                    }
                };
            }
        }
    }
    let all = |xs: &[TyId], ys: &[TyId], b: &mut [Option<TyId>]| xs.len() == ys.len() && xs.iter().zip(ys).all(|(&x, &y)| uni(tcx, x, y, b, d + 1));
    match (tcx.kind(x), tcx.kind(y)) {
        (TyKind::Ref(m, p), TyKind::Ref(n, q)) | (TyKind::RawPtr(m, p), TyKind::RawPtr(n, q)) => m == n && uni(tcx, *p, *q, b, d + 1),
        (TyKind::Slice(p), TyKind::Slice(q)) => uni(tcx, *p, *q, b, d + 1),
        (TyKind::Array(p, n), TyKind::Array(q, m)) => (n == m || *n.max(m) >= crate::ty::LENP) && uni(tcx, *p, *q, b, d + 1),
        (TyKind::Tuple(xs), TyKind::Tuple(ys)) => all(xs, ys, b),
        (TyKind::Adt(p, xs), TyKind::Adt(q, ys)) => p == q && all(xs, ys, b),
        // two different types without parameters can't be equal
        _ => any_param(tcx, x, &|_| true) || any_param(tcx, y, &|_| true),
    }
}

/// Whether variable `k` is in `t` (uni's bindings followed).
fn occurs(tcx: &Tcx, k: u32, t: TyId, b: &[Option<TyId>], d: u32) -> bool {
    d < 32 && any_param(tcx, t, &|j| j == k || matches!(b.get(j as usize), Some(Some(v)) if occurs(tcx, k, *v, b, d + 1)))
}

/// Whether two impl headers (self type, then trait arguments) may unify:
/// each side's `Param`s (impl `a`'s below `na`, `b`'s below `nb`) bound
/// consistently (`impl<T> From<T> for T` and `impl From<f64> for M` don't).
pub fn overlap(tcx: &Tcx, xs: &[TyId], ys: &[TyId], na: u32, nb: u32) -> bool {
    let mut ba = alloc::vec![None; na as usize];
    let mut bb = alloc::vec![None; nb as usize];
    xs.len() == ys.len() && xs.iter().zip(ys.iter()).all(|(&x, &y)| ov(tcx, x, y, &mut ba, &mut bb))
}

fn ov(tcx: &Tcx, a: TyId, b: TyId, ba: &mut [Option<TyId>], bb: &mut [Option<TyId>]) -> bool {
    for (t, u, bs) in [(a, b, &mut *ba), (b, a, &mut *bb)] {
        if let TyKind::Param(n) = *tcx.kind(t) {
            if let Some(slot) = bs.get_mut(n as usize) {
                // a second use: against the first binding (no more bindings)
                return match *slot {
                    Some(v) => ov(tcx, v, u, &mut [], &mut []),
                    None => {
                        *slot = Some(u);
                        true
                    }
                };
            }
        }
    }
    // (the same type with parameters is two impls' different ones, but in
    // a second use's comparison, both one impl's: G9, `Ext<T> for V<T>`
    // beside `Ext<&T> for V<T>`)
    if a == b && (ba.is_empty() && bb.is_empty() || !any_param(tcx, a, &|_| true)) {
        return true;
    }
    let all = |xs: &[TyId], ys: &[TyId], ba: &mut [Option<TyId>], bb: &mut [Option<TyId>]| xs.len() == ys.len() && xs.iter().zip(ys.iter()).all(|(&x, &y)| ov(tcx, x, y, ba, bb));
    match (tcx.kind(a), tcx.kind(b)) {
        // (a parameter not bound here: outer, or a second use's; never a
        // type that mentions it: `T` and `Wrap<T>`)
        (TyKind::Param(n), _) => !any_param(tcx, b, &|m| m == *n),
        (_, TyKind::Param(n)) => !any_param(tcx, a, &|m| m == *n),
        (TyKind::Ref(m, x), TyKind::Ref(n, y)) | (TyKind::RawPtr(m, x), TyKind::RawPtr(n, y)) => m == n && ov(tcx, *x, *y, ba, bb),
        (TyKind::Array(x, n), TyKind::Array(y, k)) => n == k && ov(tcx, *x, *y, ba, bb),
        (TyKind::Slice(x), TyKind::Slice(y)) => ov(tcx, *x, *y, ba, bb),
        (TyKind::Tuple(xs), TyKind::Tuple(ys)) => all(&xs.clone(), &ys.clone(), ba, bb),
        (TyKind::Adt(p, xs), TyKind::Adt(q, ys)) => p == q && all(&xs.clone(), &ys.clone(), ba, bb),
        (TyKind::FnPtr(xs, r), TyKind::FnPtr(ys, s)) => {
            let (r, s) = (*r, *s);
            all(&xs.clone(), &ys.clone(), ba, bb) && ov(tcx, r, s, ba, bb)
        }
        _ => false,
    }
}

impl Sema {
    pub fn trait_name(&self, tr: u32) -> &str {
        if tr == COPY {
            return "Copy";
        }
        self.sy.str(self.traits[tr as usize].name)
    }

    /// `bounds` with every supertrait bound they imply.
    pub fn bound_closure(&mut self, bounds: &[Bound]) -> Vec<Bound> {
        let mut out: Vec<Bound> = bounds.to_vec();
        let mut i = 0;
        while i < out.len() && out.len() < 256 {
            let b = out[i].clone();
            i += 1;
            if b.tr == COPY {
                continue;
            }
            let mut sargs = alloc::vec![b.ty];
            sargs.extend_from_slice(&b.args);
            for k in 0..self.traits[b.tr as usize].supers.len() {
                let s = self.traits[b.tr as usize].supers[k].clone();
                let nb = Bound { ty: self.tcx.subst(s.ty, &sargs), tr: s.tr, args: s.args.iter().map(|&t| self.tcx.subst(t, &sargs)).collect() };
                if !out.contains(&nb) {
                    out.push(nb);
                }
            }
        }
        out
    }

    /// How `ty: tr<args>` holds, if it does. `ty` and `args` are free of
    /// inference variables; `env` is the generic body's bounds (closed
    /// under supertraits) and `copy` its Copy bits.
    pub fn select(&mut self, ty: TyId, tr: u32, args: &[TyId], env: &[Bound], copy: u64) -> Option<Sel> {
        self.select_depth(ty, tr, args, env, copy, 0)
    }

    fn select_depth(&mut self, ty: TyId, tr: u32, args: &[TyId], env: &[Bound], copy: u64, depth: u32) -> Option<Sel> {
        // (G181: rustc's recursion limit is 128; 64 levels here, ~400 B of
        // board stack each, and past it E0275, not a silent failure)
        if depth > 64 {
            self.sel_overflow = true;
            return None;
        }
        if tr == COPY {
            return (!self.mentions_pending(ty) && self.tcx.is_copy_in(ty, copy)).then_some(Sel::Builtin);
        }
        // (`args` may stop before the associated types: any value matches;
        // a dyn's trait and supertraits too, 3.4.6)
        if env.iter().chain(&self.dyn_bounds(ty)).any(|b| b.ty == ty && b.tr == tr && b.args.get(..args.len()) == Some(args)) {
            return Some(Sel::Bound);
        }
        // the Fn traits: compiler-known only
        if let Some(b) = self.fn_kind(tr) {
            let (ps, r) = self.fn_sig(ty, b, env, copy, depth)?;
            let tup = self.tcx.intern(TyKind::Tuple(ps));
            return (args.first().is_none_or(|&a| a == tup) && args.get(1).is_none_or(|&o| o == r)).then_some(Sel::Builtin);
        }
        if let Some(w) = self.traits[tr as usize].fmt {
            if self.fmt_builtin(ty, w == FmtTrait::Debug, env, copy, depth) {
                return Some(Sel::Builtin);
            }
        }
        // (G133: at a dyn, an impl for exactly it first, before a blanket;
        // by the head first: a library impl decodes only if it matches)
        let exact = if matches!(self.tcx.kind(ty), TyKind::Dyn(..)) {
            (0..self.impls.len()).find(|&i| self.impls.tr(i) == tr && self.impls.self_ty(i) == ty)
        } else {
            None
        };
        for i in exact.into_iter().chain(0..self.impls.len()) {
            if self.impls.tr(i) != tr || self.sized_self(i, ty) {
                continue;
            }
            let n = self.impls.generics(i) as usize;
            let mut binds = alloc::vec![None; n];
            if !match_ty(&self.tcx, self.impls.self_ty(i), ty, &mut binds) {
                continue;
            }
            let ta = self.impls[i].trait_args.clone();
            if !match_all(&self.tcx, &ta[..args.len().min(ta.len())], args, &mut binds) {
                continue;
            }
            let bounds = self.impls[i].bounds.clone();
            // (G181: the bounds bind_projections proved, not selected again:
            // Map's `I: Iterator<Item = A>` twice a level was 2^N in a chain)
            let mut proved = 0u64;
            if binds.iter().any(|b| b.is_none()) {
                // a parameter only an associated type binds (`impl<T: Deref>
                // .. for W<T>`'s Target): its bound's projection
                proved = self.bind_projections(&bounds, &mut binds, env, copy, depth);
            }
            let Some(iargs) = binds.into_iter().collect::<Option<Vec<TyId>>>() else { continue };
            let icopy = self.impls[i].copy_params;
            let mut ok = true;
            for (bi, b) in bounds.into_iter().enumerate() {
                if bi < 64 && proved & (1u64 << bi) != 0 {
                    continue;
                }
                let bt = self.tcx.subst(b.ty, &iargs);
                let ba: Vec<TyId> = b.args.iter().map(|&t| self.tcx.subst(t, &iargs)).collect();
                if self.select_depth(bt, b.tr, &ba, env, copy, depth + 1).is_none() {
                    ok = false;
                    break;
                }
            }
            for (k, &a) in iargs.iter().enumerate() {
                if ok && k < 64 && icopy & (1u64 << k) != 0 && (self.mentions_pending(a) || !self.tcx.is_copy_in(a, copy)) {
                    ok = false;
                }
            }
            if ok {
                return Some(Sel::Impl(i as u32, iargs));
            }
        }
        // `#[derive(Hash)]`: its arguments Hash (derive's bounds)
        if let TyKind::Adt(a, xs) = self.tcx.kind(ty).clone() {
            if Some(tr) == self.hash_lang[0] && self.adtinfo[a.0 as usize].derive_hash && xs.iter().all(|&x| self.select_depth(x, tr, &[], env, copy, depth + 1).is_some()) {
                return Some(Sel::Builtin);
            }
        }
        if Some(tr) == self.clone_trait && self.clone_builtin(ty, env, copy, depth) {
            return Some(Sel::Builtin);
        }
        if Some(tr) == self.default_trait && self.default_builtin(ty, tr, env, copy, depth) {
            return Some(Sel::Builtin);
        }
        if Some(tr) == self.from_trait && args.len() == 1 && lossless(&self.tcx, args[0], ty) {
            return Some(Sel::Builtin);
        }
        // `Vec::from([1, 2])`, a HashMap's or HashSet's: as their
        // FromIterator over the array's IntoIterator
        if let (true, Some(&TyKind::Array(el, _))) = (Some(tr) == self.from_trait, args.first().map(|&a| self.tcx.kind(a))) {
            if self.from_array_elem(ty) == Some(el) {
                if let Some(Def::Trait(fi)) = self.std_item(b"iter", b"FromIterator", Ns::Type) {
                    return self.select_depth(ty, fi, &[el], env, copy, depth + 1).map(|_| Sel::Builtin);
                }
            }
        }
        // an array's, by value or reference (G3a), its Item and IntoIter
        // its equivalent's (project)
        if Some(tr) == self.iter_lang[2] {
            if let Some(e) = self.array_iter(ty) {
                return self.select_depth(e, tr, args, env, copy, depth + 1).map(|_| Sel::Builtin);
            }
        }
        if self.is_cmp_trait(tr) && (self.traits[tr as usize].generics == 0 || args == [ty]) && self.eq_builtin(ty, tr, env, copy, depth) {
            return Some(Sel::Builtin);
        }
        // the operators at the primitives, by value: `Rhs = Output = Self`
        // (a shift's Rhs any integer type); the bit ones at bool too
        if let Some(k) = self.op_k(tr) {
            let shift = matches!(k, 15 | 16 | 20 | 21);
            let ok = match *self.tcx.kind(ty) {
                TyKind::Int(it) => k != 5 || it.signed(),
                TyKind::Float(_) => k < 12 && k != 6,
                TyKind::Bool => k == 6 || k >= 12 && !shift,
                _ => false,
            };
            if ok && args.iter().enumerate().all(|(i, &a)| a == ty || shift && i == 0 && matches!(self.tcx.kind(a), TyKind::Int(_))) {
                return Some(Sel::Builtin);
            }
        }
        None
    }

    /// Whether impl `i` surely doesn't apply to `ty`: its self type doesn't
    /// match, or a bound of it, its type and written arguments bound by
    /// the self type, fails (at any associated types: `impl<I: It> It for
    /// &mut I`'s `I: It<Item = _>` at `&mut Acc`).
    pub fn impl_fails(&mut self, i: usize, ty: TyId, env: &[Bound], copy: u64) -> bool {
        self.impl_fails_at(i, ty, &[], env, copy)
    }

    /// `impl_fails`, with the trait arguments known (None: not yet) bound
    /// too (G120: `impl<T, U: Into<T>> Tf<U> for T` at `i8: Tf<u8>`).
    /// G208: impl `i` is for a bare parameter not written `?Sized` and
    /// `ty` is a dyn: rustc's implicit `Sized` bound, so it doesn't apply
    /// (`impl<I: It> Tr for I` beside `impl<T> Tr for dyn It<Item = T>`).
    fn sized_self(&mut self, i: usize, ty: TyId) -> bool {
        // (G219: a slice and str too; G234: a struct ending in one)
        self.tcx.unsized_tail(ty).is_some() && matches!(*self.tcx.kind(self.impls.self_ty(i)), TyKind::Param(k) if k >= 64 || self.impls[i].unsized_ok & (1u64 << k) == 0)
    }

    /// Whether `tr` has compiler-known impls (beside any written).
    pub fn compiler_known(&self, tr: u32) -> bool {
        self.fn_kind(tr).is_some() || self.traits[tr as usize].fmt.is_some() || self.is_cmp_trait(tr) || self.op_k(tr).is_some() || [self.clone_trait, self.default_trait, self.from_trait, self.iter_lang[2], self.hash_lang[0]].contains(&Some(tr))
    }

    pub fn impl_fails_at(&mut self, i: usize, ty: TyId, args: &[Option<TyId>], env: &[Bound], copy: u64) -> bool {
        if self.sized_self(i, ty) {
            return true;
        }
        let mut binds = alloc::vec![None; self.impls.generics(i) as usize];
        if !match_ty(&self.tcx, self.impls.self_ty(i), ty, &mut binds) {
            return true;
        }
        for (&p, a) in self.impls[i].trait_args.iter().zip(args) {
            if a.is_some_and(|a| !match_ty(&self.tcx, p, a, &mut binds)) {
                return true;
            }
        }
        let iargs: Vec<TyId> = binds.iter().enumerate().map(|(k, b)| b.unwrap_or_else(|| self.tcx.intern(TyKind::Param(HOLE + k as u32)))).collect();
        for b in self.impls[i].bounds.clone() {
            let d = self.traits[b.tr as usize].declared as usize;
            let bt = self.tcx.subst(b.ty, &iargs);
            let ba: Vec<TyId> = b.args[..d.min(b.args.len())].iter().map(|&t| self.tcx.subst(t, &iargs)).collect();
            // (unknown yet: a closure not analyzed, its kind not known)
            if has_hole(&self.tcx, bt) || self.mentions_pending(bt) {
                continue;
            }
            if ba.iter().any(|&t| has_hole(&self.tcx, t)) {
                // a parameter only this bound fixes (G101, `V: Bor<[T]>` at
                // `String`): no impl's header may match, holes as any type,
                // where only impls decide (no bound, no compiler-known rule)
                // (a bare parameter may be anything; `Option<T>` only what
                // an impl's header or a bound gives: G121, a body's own
                // parameters unify with any type in `overlap`)
                if matches!(self.tcx.kind(bt), TyKind::Param(_)) || env.iter().any(|e| e.ty == bt && e.tr == b.tr) || self.compiler_known(b.tr) {
                    continue;
                }
                let mut ys = alloc::vec![bt];
                ys.extend_from_slice(&ba);
                let fits = |s: &mut Self, k: usize| {
                    if s.impls.tr(k) != b.tr {
                        return false;
                    }
                    let mut xs = alloc::vec![s.impls[k].self_ty];
                    xs.extend_from_slice(&s.impls[k].trait_args[..ba.len().min(s.impls[k].trait_args.len())]);
                    s.impls[k].tr == b.tr && overlap(&s.tcx, &xs, &ys[..xs.len()], s.impls[k].generics, 0)
                };
                if !(0..self.impls.len()).any(|k| fits(self, k)) {
                    return true;
                }
                continue;
            }
            if self.select(bt, b.tr, &ba, env, copy).is_none() {
                return true;
            }
        }
        false
    }

    /// Whether impls with headers `xs` and `ys` (self type, trait
    /// arguments), `nx` and `ny` parameters and bounds `bx` and `by` can't
    /// both apply (G25, G134: rustc's negative reasoning in coherence):
    /// with the headers unified (`ys`'s Param(j) as nx + j), a bound of
    /// either fails at concrete types, and no other crate could add that
    /// impl (its trait or its type is this crate's, or it's an Fn trait,
    /// #[fundamental]). `std`: the impls are std-lite's own (G157), so
    /// std's traits and types are this crate's.
    pub fn excludes(&mut self, xs: &[TyId], nx: u32, bx: &[Bound], ys: &[TyId], ny: u32, by: &[Bound], std: bool) -> bool {
        let n = (nx + ny) as usize;
        // (a parameter outside `ys`'s own: no claim)
        if ys.iter().any(|&t| any_param(&self.tcx, t, &|k| k >= ny)) {
            return false;
        }
        let shift: Vec<TyId> = (nx..nx + ny).map(|j| self.tcx.intern(TyKind::Param(j))).collect();
        let ys: Vec<TyId> = ys.iter().map(|&t| self.tcx.subst(t, &shift)).collect();
        let mut binds = alloc::vec![None; n];
        // (headers that can't unify can't both apply)
        if !xs.iter().zip(&ys).all(|(&x, &y)| uni(&self.tcx, x, y, &mut binds, 0)) {
            return true;
        }
        // each variable its binding, chains followed (an unbound one, or a
        // cycle's, stays a parameter: its bounds are skipped)
        let mut args: Vec<TyId> = binds.iter().enumerate().map(|(k, b)| b.unwrap_or_else(|| self.tcx.intern(TyKind::Param(k as u32)))).collect();
        for _ in 0..8 {
            args = args.clone().iter().map(|&t| self.tcx.subst(t, &args)).collect();
        }
        let (ax, ay) = args.split_at(nx as usize);
        self.bound_fails(bx, ax, std) || self.bound_fails(by, ay, std)
    }

    /// Whether a bound of `bs` at `iargs` fails at concrete types, its
    /// trait or type this crate's (excludes').
    #[inline(never)]
    fn bound_fails(&mut self, bs: &[Bound], iargs: &[TyId], std: bool) -> bool {
        let n = iargs.len() as u32;
        for b in bs {
            if b.tr == COPY {
                continue;
            }
            let d = self.traits[b.tr as usize].declared as usize;
            let ts = &b.args[..d.min(b.args.len())];
            if core::iter::once(&b.ty).chain(ts).any(|&t| any_param(&self.tcx, t, &|k| k >= n)) {
                continue;
            }
            let bt = self.tcx.subst(b.ty, iargs);
            let ba: Vec<TyId> = ts.iter().map(|&t| self.tcx.subst(t, iargs)).collect();
            if core::iter::once(&bt).chain(&ba).any(|&t| any_param(&self.tcx, t, &|_| true)) {
                continue;
            }
            let local = |f: FileId| f == FileId(0) || self.mod_files.iter().any(|m| m.2 == f) || (std && self.is_std_file(f));
            let mine = local(self.traits[b.tr as usize].file) || matches!(*self.tcx.kind(bt), TyKind::Adt(a, _) if local(self.tcx.adt(a).file)) || self.fn_kind(b.tr).is_some();
            if mine && self.select(bt, b.tr, &ba, &[], 0).is_none() {
                return true;
            }
        }
        false
    }

    /// The signature of `ty` as an implementor of the Fn trait of kind
    /// `b`: a closure of kind K <= b, a fn item or pointer, or `&F` (F:
    /// Fn) and `&mut F` (F: FnMut; not as Fn), std's blanket impls.
    fn fn_sig(&mut self, ty: TyId, b: crate::ty::ClosureKind, env: &[Bound], copy: u64, depth: u32) -> Option<(Vec<TyId>, TyId)> {
        use crate::ty::ClosureKind as K;
        match self.tcx.kind(ty).clone() {
            TyKind::Closure(c, xs) => {
                let cd = &self.tcx.closures[c.0 as usize];
                if cd.pending || cd.kind as u8 > b as u8 {
                    return None;
                }
                let (mut ps, r) = self.sig_of(cd.body, &xs);
                ps.remove(0);
                Some((ps, r))
            }
            TyKind::FnDef(f, xs) => Some(self.sig_of(f, &xs)),
            TyKind::FnPtr(ps, r) => Some((ps, r)),
            TyKind::Ref(m, x) => {
                if m == Mutbl::Mut && b == K::Fn {
                    return None;
                }
                let need = if m == Mutbl::Mut { K::FnMut } else { K::Fn };
                // F's own (a bound's, or its kind's)
                let tr = self.fn_trait(need);
                if let Some(bd) = env.iter().find(|bd| bd.ty == x && bd.tr == tr) {
                    let tup = bd.args[0];
                    let TyKind::Tuple(ps) = self.tcx.kind(tup).clone() else { return None };
                    return Some((ps, bd.args[1]));
                }
                if depth > 32 || matches!(self.tcx.kind(x), TyKind::Param(_)) {
                    return None;
                }
                self.fn_sig(x, need, env, copy, depth + 1)
            }
            _ => None,
        }
    }

    /// Binds the impl parameters in `binds` that only appear as a bound's
    /// associated type argument, from that bound's projection.
    /// G181: returns the bounds it proved (bit k: `bounds[k]`): each of
    /// their associated types projected from a selection of `bt: tr<pre..>`
    /// and matched, so the whole bound holds without a second selection.
    fn bind_projections(&mut self, bounds: &[Bound], binds: &mut [Option<TyId>], env: &[Bound], copy: u64, depth: u32) -> u64 {
        let holes: Vec<TyId> = (0..binds.len()).map(|k| self.tcx.intern(TyKind::Param(HOLE + k as u32))).collect();
        let mut proved = 0u64;
        for (bi, b) in bounds.iter().enumerate() {
            let d = self.traits[b.tr as usize].declared as usize;
            let cur: Vec<TyId> = binds.iter().zip(holes.iter()).map(|(b, &h)| b.unwrap_or(h)).collect();
            let bt = self.tcx.subst(b.ty, &cur);
            let pre: Vec<TyId> = b.args.iter().take(d).map(|&t| self.tcx.subst(t, &cur)).collect();
            if has_hole(&self.tcx, bt) || pre.iter().any(|&t| has_hole(&self.tcx, t)) {
                continue;
            }
            // `Item = T`, and through a pattern (G26: Copied's `Item = &'a
            // T`, FilterMap's `F: FnMut(I::Item) -> Option<B>`)
            let mut all = bi < 64 && b.args.len() > d;
            for (k, &a) in b.args.iter().enumerate().skip(d) {
                let mut ok = false;
                if any_param(&self.tcx, a, &|p| binds.get(p as usize) == Some(&None)) {
                    if let Some(v) = self.project_depth(bt, b.tr, &pre, k, env, copy, depth + 1) {
                        ok = match_ty(&self.tcx, a, v, binds);
                    }
                }
                all &= ok;
            }
            if all {
                proved |= 1u64 << bi;
            }
        }
        proved
    }

    /// The value of `ty: tr<pre..>`'s trait argument `pos` (an associated
    /// type): from a bound in `env`, or the selected impl.
    pub fn project(&mut self, ty: TyId, tr: u32, pre: &[TyId], pos: usize, env: &[Bound]) -> Option<TyId> {
        self.project_depth(ty, tr, pre, pos, env, 0, 0)
    }

    /// `project` in a body with Copy bits `copy` (G10: Copied's `T: Copy`).
    pub fn project_in(&mut self, ty: TyId, tr: u32, pre: &[TyId], pos: usize, env: &[Bound], copy: u64) -> Option<TyId> {
        self.project_depth(ty, tr, pre, pos, env, copy, 0)
    }

    fn project_depth(&mut self, ty: TyId, tr: u32, pre: &[TyId], pos: usize, env: &[Bound], copy: u64, depth: u32) -> Option<TyId> {
        if let Some(b) = env.iter().chain(&self.dyn_bounds(ty)).find(|b| b.ty == ty && b.tr == tr && b.args.get(..pre.len()) == Some(pre)) {
            return b.args.get(pos).copied();
        }
        match self.select_depth(ty, tr, pre, env, copy, depth)? {
            Sel::Impl(i, iargs) => {
                let a = *self.impls[i as usize].trait_args.get(pos)?;
                Some(self.tcx.subst(a, &iargs))
            }
            // a compiler-known operator's Output
            Sel::Builtin if self.op_k(tr).is_some() => Some(ty),
            Sel::Builtin if Some(tr) == self.iter_lang[2] => {
                let e = self.array_iter(ty)?;
                self.project_depth(e, tr, pre, pos, env, copy, depth + 1)
            }
            // a callable's Output
            Sel::Builtin => self.fn_kind(tr).and_then(|b| self.fn_sig(ty, b, env, copy, depth)).map(|x| x.1),
            _ => None,
        }
    }

    /// G219: `<ty as tr>::item` (`pos`) for a `ty` with a signature's
    /// parameters (`[T]`), where no body's bounds are known yet: the one
    /// impl whose header matches, its where-clauses assumed (they hold
    /// where it's used, `T: Clone` in `fn own<T: Clone>`).
    pub fn project_header(&mut self, ty: TyId, tr: u32, pre: &[TyId], pos: usize) -> Option<TyId> {
        let mut hit = None;
        for i in 0..self.impls.len() {
            if self.impls.tr(i) != tr || self.sized_self(i, ty) {
                continue;
            }
            let mut binds = alloc::vec![None; self.impls.generics(i) as usize];
            let ta = self.impls[i].trait_args.clone();
            if !match_ty(&self.tcx, self.impls.self_ty(i), ty, &mut binds) || !match_all(&self.tcx, &ta[..pre.len().min(ta.len())], pre, &mut binds) {
                continue;
            }
            if hit.is_some() {
                return None;
            }
            hit = Some((*ta.get(pos)?, binds.into_iter().collect::<Option<Vec<TyId>>>()?));
        }
        let (a, iargs) = hit?;
        Some(self.tcx.subst(a, &iargs))
    }

    /// PartialEq, Eq, PartialOrd or Ord.
    pub fn is_cmp_trait(&self, tr: u32) -> bool {
        [self.peq_trait, self.eq_trait, self.pord_trait, self.ord_trait].contains(&Some(tr))
    }

    /// The compiler-known PartialEq, Eq, PartialOrd and Ord impls (the
    /// partial ones at `Rhs = Self`): scalars, `str`, raw and fn pointers,
    /// and tuples, arrays, slices, references and ADTs deriving the trait
    /// of such. Floats are PartialEq and PartialOrd only.
    fn eq_builtin(&mut self, ty: TyId, tr: u32, env: &[Bound], copy: u64, depth: u32) -> bool {
        let total = Some(tr) == self.eq_trait || Some(tr) == self.ord_trait;
        let sub = |s: &mut Sema, t: TyId| {
            let a: Vec<TyId> = if total { Vec::new() } else { alloc::vec![t] };
            s.select_depth(t, tr, &a, env, copy, depth + 1).is_some()
        };
        match self.tcx.kind(ty).clone() {
            TyKind::Int(_) | TyKind::Bool | TyKind::Char | TyKind::Str | TyKind::Never | TyKind::RawPtr(..) | TyKind::FnPtr(..) => true,
            TyKind::Float(_) => !total,
            TyKind::Tuple(ts) => ts.iter().all(|&t| sub(self, t)),
            TyKind::Array(e, _) | TyKind::Slice(e) | TyKind::Ref(_, e) => sub(self, e),
            TyKind::Adt(a, args) => {
                let info = &self.adtinfo[a.0 as usize];
                let derived = if Some(tr) == self.peq_trait {
                    info.derive_eq
                } else if Some(tr) == self.eq_trait {
                    info.derive_total_eq
                } else if Some(tr) == self.pord_trait {
                    info.derive_pord
                } else {
                    info.derive_ord
                };
                derived && args.iter().all(|&t| sub(self, t))
            }
            _ => false,
        }
    }

    /// The compiler-known Clone impls (no user impl matched): Copy types,
    /// tuples and arrays of Clone, and `#[derive(Clone)]` ADTs whose
    /// arguments are Clone (derive's `T: Clone` bounds).
    fn clone_builtin(&mut self, ty: TyId, env: &[Bound], copy: u64, depth: u32) -> bool {
        // (G215: a closure before its capture analysis, at a method's
        // probe, `map(|x| ..).clone()`: Clone if its captures are, known
        // later; its body's obligations check it again then)
        if let TyKind::Closure(c, _) = *self.tcx.kind(ty) {
            if self.tcx.closures[c.0 as usize].pending {
                return true;
            }
        }
        if self.tcx.is_copy_in(ty, copy) {
            return true;
        }
        let Some(tr) = self.clone_trait else { return false };
        let sub = |s: &mut Sema, t: TyId| s.select_depth(t, tr, &[], env, copy, depth + 1).is_some();
        match self.tcx.kind(ty).clone() {
            TyKind::Tuple(ts) => ts.iter().all(|&t| sub(self, t)),
            TyKind::Array(e, _) => sub(self, e),
            TyKind::Adt(a, args) => self.adtinfo[a.0 as usize].derive_clone && args.iter().all(|&t| sub(self, t)),
            // (G217: a closure whose captures are Clone, rustc's: a `&mut`
            // or unique one's `&mut T` isn't)
            TyKind::Closure(c, xs) => self.tcx.upvar_tys(c, &xs).iter().all(|&t| sub(self, t)),
            _ => false,
        }
    }

    /// The compiler-known Default impls: scalars, `&str`, Option, tuples
    /// and arrays of Default, and `#[derive(Default)]` ADTs (a struct's
    /// arguments Default; an enum's unbounded).
    fn default_builtin(&mut self, ty: TyId, tr: u32, env: &[Bound], copy: u64, depth: u32) -> bool {
        let sub = |s: &mut Sema, t: TyId| s.select_depth(t, tr, &[], env, copy, depth + 1).is_some();
        match self.tcx.kind(ty).clone() {
            TyKind::Int(_) | TyKind::Float(_) | TyKind::Bool | TyKind::Char => true,
            TyKind::Ref(Mutbl::Not, x) => *self.tcx.kind(x) == TyKind::Str,
            TyKind::Tuple(ts) => ts.iter().all(|&t| sub(self, t)),
            TyKind::Array(e, n) => n == 0 || n <= 32 && sub(self, e),
            TyKind::Adt(a, _) if Some(a) == self.tcx.lang.option => true,
            TyKind::Adt(a, args) => {
                let enm = self.tcx.adt(a).kind == crate::ty::AdtKind::Enum;
                self.adtinfo[a.0 as usize].derive_default.is_some() && (enm || args.iter().all(|&t| sub(self, t)))
            }
            _ => false,
        }
    }

    /// The compiler-known Display/Debug impls: primitives and `str`
    /// (through references), and for Debug tuples, arrays, slices and
    /// ADTs with `#[derive(Debug)]` (whose parameters must be Debug).
    fn fmt_builtin(&mut self, ty: TyId, debug: bool, env: &[Bound], copy: u64, depth: u32) -> bool {
        let tr = if debug { self.debug_trait } else { self.display_trait };
        let sub = |s: &mut Sema, t: TyId| s.select_depth(t, tr, &[], env, copy, depth + 1).is_some();
        match self.tcx.kind(ty).clone() {
            TyKind::Int(_) | TyKind::Float(_) | TyKind::Bool | TyKind::Char | TyKind::Str | TyKind::Never => true,
            TyKind::Ref(_, x) => sub(self, x),
            TyKind::Tuple(ts) => debug && ts.iter().all(|&x| sub(self, x)),
            TyKind::Array(x, _) | TyKind::Slice(x) => debug && sub(self, x),
            // std-lite's String (as str), Vec<T> (Debug, as [T]) and Box<T> (as T)
            // fmt::Error's Display is core's text (G135)
            TyKind::Adt(a, _) if Some(a) == self.lang_string || Some(a) == self.fmt_error => true,
            TyKind::Adt(a, args) if Some(a) == self.lang_vec => debug && sub(self, args[0]),
            TyKind::Adt(a, args) if Some(a) == self.lang_box => sub(self, args[0]),
            TyKind::Adt(a, args) => debug && self.adtinfo[a.0 as usize].derive_debug && args.iter().all(|&x| sub(self, x)),
            _ => false,
        }
    }

    /// `ty: tr<args>` holds by an impl, a bound or a builtin; with
    /// `ty` and `args` concrete or the body's own `Param`s.
    pub fn implements(&mut self, ty: TyId, tr: u32, args: &[TyId], env: &[Bound], copy: u64) -> bool {
        self.select(ty, tr, args, env, copy).is_some()
    }

    /// The user `fmt` a Display (or Debug) of concrete `ty` calls, at its
    /// impl's arguments (None: compiler-known, or none).
    pub fn user_fmt(&mut self, ty: TyId, debug: bool) -> Option<(FnId, Vec<TyId>)> {
        let tr = if debug { self.debug_trait } else { self.display_trait };
        match self.select(ty, tr, &[], &[], 0)? {
            Sel::Impl(i, args) => self.impls[i as usize].methods.first().copied().flatten().map(|m| (m, args)),
            _ => None,
        }
    }

    /// The function a call of trait method `decl` at concrete `args`
    /// (`[Self, trait args, method args]`) goes to, with its type
    /// arguments: the impl's method or the trait's default body.
    pub fn resolve_trait_call(&mut self, decl: FnId, args: &[TyId]) -> Option<(FnId, Vec<TyId>)> {
        let (tr, item) = *self.trait_decls.get(&decl)?;
        let tg = self.traits[tr as usize].generics as usize;
        let (self_ty, targs, own) = (args[0], &args[1..1 + tg], &args[1 + tg..]);
        match self.select(self_ty, tr, targs, &[], 0)? {
            Sel::Impl(i, mut iargs) => match self.impls[i as usize].methods[item as usize] {
                Some(m) => {
                    iargs.extend_from_slice(own);
                    Some((m, iargs))
                }
                None => Some((decl, args.to_vec())),
            },
            Sel::Builtin if Some(tr) == self.clone_trait => Some((crate::ir::build::clone_fn(self, self_ty), Vec::new())),
            Sel::Builtin if Some(tr) == self.hash_lang[0] => Some((crate::ir::build::hash_fn(self, self_ty, *own.first()?), Vec::new())),
            Sel::Builtin if Some(tr) == self.from_trait => Some((crate::ir::build::from_fn(self, targs[0], self_ty), Vec::new())),
            Sel::Builtin if Some(tr) == self.iter_lang[2] => Some((crate::ir::build::array_iter_fn(self, self_ty)?, Vec::new())),
            Sel::Builtin if Some(tr) == self.default_trait => Some((crate::ir::build::default_fn(self, self_ty), Vec::new())),
            // `eq`: `rs.eq.N`; `ne`: the default body
            Sel::Builtin if Some(tr) == self.peq_trait && item == 0 => Some((crate::ir::build::eq_fn(self, self_ty), Vec::new())),
            Sel::Builtin if Some(tr) == self.peq_trait => Some((decl, args.to_vec())),
            // `partial_cmp`, `cmp`: `rs.pcmp.N`, `rs.cmp.N`; the rest
            // (`lt`, `max`, ..) the default bodies
            Sel::Builtin if (Some(tr) == self.pord_trait || Some(tr) == self.ord_trait) && item == 0 => {
                Some((crate::ir::build::cmp_fn(self, self_ty, Some(tr) == self.pord_trait), Vec::new()))
            }
            Sel::Builtin if Some(tr) == self.pord_trait || Some(tr) == self.ord_trait => Some((decl, args.to_vec())),
            // (the Rhs: Self's, or a shift's own)
            Sel::Builtin if self.op_k(tr).is_some() => Some((crate::ir::build::op_fn(self, self_ty, targs.first().copied().unwrap_or(self_ty), tr - self.arith_base?), Vec::new())),
            Sel::Builtin => {
                let fmt = self.traits[tr as usize].fmt?;
                Some((crate::ir::build::fmt_impl_fn(self, self_ty, fmt == FmtTrait::Debug), Vec::new()))
            }
            Sel::Bound => None,
        }
    }
}

impl Sema {
    /// `Dyn(tr, args)`'s bound and its supertraits' (contract 3.4.6).
    pub fn dyn_bounds(&mut self, ty: TyId) -> Vec<Bound> {
        match self.tcx.kind(ty).clone() {
            TyKind::Dyn(tr, args) => self.bound_closure(&[Bound { ty, tr, args }]),
            _ => Vec::new(),
        }
    }

    /// A `dyn tr`'s vtable methods in slot order (contract 3.4.3):
    /// bound_closure's order of tr and its supertraits, each once, then
    /// each trait's items; an Fn trait's call is (it, MAX).
    pub fn vtable_methods(&mut self, tr: u32) -> Vec<(u32, u32)> {
        let args = (0..=self.traits[tr as usize].generics).map(|i| self.tcx.intern(TyKind::Param(i))).collect::<Vec<_>>();
        let mut out: Vec<(u32, u32)> = Vec::new();
        for b in self.bound_closure(&[Bound { ty: args[0], tr, args: args[1..].to_vec() }]) {
            if b.tr == COPY || b.ty != args[0] || out.iter().any(|x| x.0 == b.tr) {
                continue;
            }
            if self.fn_kind(b.tr).is_some() {
                out.push((b.tr, u32::MAX));
            }
            out.extend((0..self.traits[b.tr as usize].items.len() as u32).map(|i| (b.tr, i)));
        }
        out
    }

    /// Whether a vtable calls item `i` of `tr` (by reference or
    /// `self: Box<Self>`, G139; not `where Self: Sized`); an Fn trait's
    /// call but FnOnce's.
    pub fn dispatchable(&self, tr: u32, i: u32) -> bool {
        match self.traits[tr as usize].items.get(i as usize) {
            Some(it) => !it.sized && matches!(it.self_kind, SelfKind::Ref | SelfKind::RefMut | SelfKind::Boxed),
            // (G243: FnOnce's too, through a `Box<dyn FnOnce>`)
            None => true,
        }
    }

    /// Whether `dyn tr` breaks object safety (E0038, contract 3.4.2): an
    /// associated const, or a method that isn't `where Self: Sized` with
    /// no receiver, its own type parameters, or `Self` outside its
    /// receiver. (A `Sized` supertrait isn't seen: a missed error.)
    pub fn not_object_safe(&mut self, tr: u32) -> bool {
        self.vtable_methods(tr).into_iter().any(|(t, i)| {
            let ti = &self.traits[t as usize];
            let Some(it) = ti.items.get(i as usize) else { return false };
            let f = self.tcx.func(it.decl);
            let self_in = |x: TyId| any_param(&self.tcx, x, &|n| n == 0);
            !it.sized && (it.self_kind == SelfKind::None || f.generics > 1 + ti.generics || f.params.iter().skip(1).any(|&x| self_in(x)) || self_in(f.ret))
        })
    }
}
