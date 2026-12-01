//! Type inference variables and unification, one function body at a time.
//!
//! A variable is a `TyId` with bit 31 set; its number indexes `Infer::vars`.
//! Compound types holding variables (`Option<?0>`) are interned in `Tcx`
//! like any other; variable numbers restart with each body, so those
//! entries are shared between bodies rather than piling up. `resolve`
//! replaces every variable by its value (integer variables fall back to
//! `i32`, float variables to `f64`).

use alloc::vec::Vec;

use crate::ty::{Tcx, TyId, TyKind, LENP, LENV};

pub const VAR_BIT: u32 = 1 << 31;

pub fn is_var(t: TyId) -> bool {
    t.0 & VAR_BIT != 0
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VarKind {
    /// Any type.
    Gen,
    /// An integer literal's type.
    Int,
    /// A float literal's type.
    Float,
    /// The type of an expression that diverges: falls back to `()`.
    Diverging,
}

#[derive(Clone, Copy, Debug)]
struct Var {
    kind: VarKind,
    val: Option<TyId>,
}

#[derive(Default, Clone)]
pub struct Infer {
    vars: Vec<Var>,
    /// While a [`Infer::snapshot`] is open: each binding's variable, to
    /// undo it (bind only ever sets an unbound variable).
    undo: Vec<u32>,
    snaps: u32,
}

/// A point [`Infer::rollback`] returns to: the variable count and the undo
/// log's length.
#[derive(Clone, Copy)]
pub struct Snap(usize, usize);

impl Infer {
    pub fn clear(&mut self) {
        self.vars.clear();
    }

    /// Drops a buffer grown big (one big body's), keeping small ones.
    pub fn trim(&mut self) {
        if self.vars.capacity() * core::mem::size_of::<Var>() > super::typeck::SCRATCH_MAX {
            self.vars = alloc::vec::Vec::new();
        }
    }

    pub fn new_var(&mut self, kind: VarKind) -> TyId {
        self.vars.push(Var { kind, val: None });
        TyId(VAR_BIT | (self.vars.len() as u32 - 1))
    }

    /// G209: a length variable (a fn's const parameter at a call): a
    /// general variable, bound to an array of the length.
    pub fn new_len(&mut self) -> u32 {
        LENV + (self.new_var(VarKind::Gen).0 & !VAR_BIT).min(0xFFFF)
    }

    /// Length `n`, through a bound length variable: still one (its
    /// variable) if unbound.
    fn len(&self, tcx: &Tcx, n: u32) -> Result<u32, TyId> {
        if !(LENV..LENP).contains(&n) {
            return Ok(n);
        }
        let v = self.shallow(TyId(VAR_BIT | (n - LENV)));
        if is_var(v) {
            return Err(v);
        }
        match tcx.kind(v) {
            TyKind::Array(_, k) => self.len(tcx, *k),
            _ => Ok(n),
        }
    }

    /// The kind of an unbound variable (after `shallow`).
    pub fn var_kind(&self, t: TyId) -> Option<VarKind> {
        if is_var(t) {
            Some(self.vars[(t.0 & !VAR_BIT) as usize].kind)
        } else {
            None
        }
    }

    /// Follows variable bindings to a non-variable or an unbound variable.
    pub fn shallow(&self, mut t: TyId) -> TyId {
        while is_var(t) {
            match self.vars[(t.0 & !VAR_BIT) as usize].val {
                Some(v) => t = v,
                None => break,
            }
        }
        t
    }

    fn bind(&mut self, v: TyId, t: TyId) {
        let i = v.0 & !VAR_BIT;
        self.vars[i as usize].val = Some(t);
        if self.snaps > 0 {
            self.undo.push(i);
        }
    }

    /// Start recording bindings, so [`Infer::rollback`] can undo them
    /// without a copy of every variable; [`Infer::release`] ends it.
    pub fn snapshot(&mut self) -> Snap {
        self.snaps += 1;
        Snap(self.vars.len(), self.undo.len())
    }

    /// Back to `s`: the variables made since dropped, the bindings undone.
    pub fn rollback(&mut self, s: Snap) {
        while self.undo.len() > s.1 {
            let i = self.undo.pop().unwrap_or(0) as usize;
            if let Some(v) = self.vars.get_mut(i) {
                v.val = None;
            }
        }
        self.vars.truncate(s.0);
    }

    /// The end of a snapshot (after its last rollback).
    pub fn release(&mut self) {
        self.snaps -= 1;
        if self.snaps == 0 {
            self.undo.clear();
        }
    }

    /// Unifies `a` and `b`; false (with nothing bound that matters) if they
    /// can't be equal.
    pub fn unify(&mut self, tcx: &Tcx, a: TyId, b: TyId) -> bool {
        let a = self.shallow(a);
        let b = self.shallow(b);
        if a == b {
            return true;
        }
        match (self.var_kind(a), self.var_kind(b)) {
            (Some(ka), Some(kb)) => {
                // keep the more specific kind
                match (ka, kb) {
                    (VarKind::Gen | VarKind::Diverging, _) => self.bind(a, b),
                    (_, VarKind::Gen | VarKind::Diverging) => self.bind(b, a),
                    (x, y) if x == y => self.bind(a, b),
                    _ => return false,
                }
                true
            }
            (Some(k), None) => self.bind_to(a, k, tcx, b),
            (None, Some(k)) => self.bind_to(b, k, tcx, a),
            (None, None) => {
                let (ka, kb) = (tcx.kind(a), tcx.kind(b));
                match (ka, kb) {
                    (TyKind::Tuple(x), TyKind::Tuple(y)) if x.len() == y.len() => {
                        let pairs: Vec<(TyId, TyId)> = x.iter().copied().zip(y.iter().copied()).collect();
                        pairs.into_iter().all(|(p, q)| self.unify(tcx, p, q))
                    }
                    (TyKind::Ref(m, x), TyKind::Ref(n, y)) | (TyKind::RawPtr(m, x), TyKind::RawPtr(n, y)) if m == n => {
                        let (x, y) = (*x, *y);
                        self.unify(tcx, x, y)
                    }
                    (TyKind::Array(x, n), TyKind::Array(y, k)) => {
                        let (x, y) = (*x, *y);
                        // (G209: a length variable binds to the other array)
                        let ok = match (self.len(tcx, *n), self.len(tcx, *k)) {
                            (Ok(n), Ok(k)) => n == k,
                            (Err(v), Err(w)) if v == w => true,
                            (Err(v), _) => self.bind_to(v, VarKind::Gen, tcx, b),
                            (_, Err(w)) => self.bind_to(w, VarKind::Gen, tcx, a),
                        };
                        ok && self.unify(tcx, x, y)
                    }
                    (TyKind::Slice(x), TyKind::Slice(y)) => {
                        let (x, y) = (*x, *y);
                        self.unify(tcx, x, y)
                    }
                    (TyKind::FnDef(p, x), TyKind::FnDef(q, y)) if p == q && x.len() == y.len() => {
                        let pairs: Vec<(TyId, TyId)> = x.iter().copied().zip(y.iter().copied()).collect();
                        pairs.into_iter().all(|(p, q)| self.unify(tcx, p, q))
                    }
                    // (G35: another body's closure, at a caller's variables)
                    (TyKind::Closure(p, x), TyKind::Closure(q, y)) if p == q && x.len() == y.len() => {
                        let pairs: Vec<(TyId, TyId)> = x.iter().copied().zip(y.iter().copied()).collect();
                        pairs.into_iter().all(|(p, q)| self.unify(tcx, p, q))
                    }
                    (TyKind::Adt(p, x), TyKind::Adt(q, y)) if p == q && x.len() == y.len() => {
                        let pairs: Vec<(TyId, TyId)> = x.iter().copied().zip(y.iter().copied()).collect();
                        pairs.into_iter().all(|(p, q)| self.unify(tcx, p, q))
                    }
                    // (G208: `dyn It<Item = ?T>`, a generic dyn impl's)
                    (TyKind::Dyn(p, x), TyKind::Dyn(q, y)) if p == q && x.len() == y.len() => {
                        let pairs: Vec<(TyId, TyId)> = x.iter().copied().zip(y.iter().copied()).collect();
                        pairs.into_iter().all(|(p, q)| self.unify(tcx, p, q))
                    }
                    (TyKind::FnPtr(x, r), TyKind::FnPtr(y, s)) if x.len() == y.len() => {
                        let mut pairs: Vec<(TyId, TyId)> = x.iter().copied().zip(y.iter().copied()).collect();
                        pairs.push((*r, *s));
                        pairs.into_iter().all(|(p, q)| self.unify(tcx, p, q))
                    }
                    _ => false,
                }
            }
        }
    }

    fn bind_to(&mut self, v: TyId, k: VarKind, tcx: &Tcx, t: TyId) -> bool {
        let ok = match k {
            VarKind::Gen | VarKind::Diverging => !self.occurs(tcx, v, t),
            VarKind::Int => matches!(tcx.kind(t), TyKind::Int(_)),
            VarKind::Float => matches!(tcx.kind(t), TyKind::Float(_)),
        };
        if ok {
            self.bind(v, t);
        }
        ok
    }

    fn occurs(&self, tcx: &Tcx, v: TyId, t: TyId) -> bool {
        let t = self.shallow(t);
        if t == v {
            return true;
        }
        if is_var(t) {
            return false;
        }
        match tcx.kind(t) {
            TyKind::Tuple(xs) | TyKind::Adt(_, xs) | TyKind::FnDef(_, xs) | TyKind::Closure(_, xs) | TyKind::Dyn(_, xs) => xs.iter().any(|&x| self.occurs(tcx, v, x)),
            TyKind::Ref(_, x) | TyKind::RawPtr(_, x) | TyKind::Array(x, _) | TyKind::Slice(x) => self.occurs(tcx, v, *x),
            TyKind::FnPtr(xs, r) => xs.iter().any(|&x| self.occurs(tcx, v, x)) || self.occurs(tcx, v, *r),
            _ => false,
        }
    }

    /// Whether `t` still holds an unbound variable.
    pub fn has_vars(&self, tcx: &Tcx, t: TyId) -> bool {
        let t = self.shallow(t);
        if is_var(t) {
            return true;
        }
        match tcx.kind(t) {
            TyKind::Tuple(xs) | TyKind::Adt(_, xs) | TyKind::FnDef(_, xs) | TyKind::Closure(_, xs) | TyKind::Dyn(_, xs) => xs.iter().any(|&x| self.has_vars(tcx, x)),
            TyKind::Array(x, n) => self.len(tcx, *n).is_err() || self.has_vars(tcx, *x),
            TyKind::Ref(_, x) | TyKind::RawPtr(_, x) | TyKind::Slice(x) => self.has_vars(tcx, *x),
            TyKind::FnPtr(xs, r) => xs.iter().any(|&x| self.has_vars(tcx, x)) || self.has_vars(tcx, *r),
            _ => false,
        }
    }

    /// Applies the defaults to every unbound variable: integer → `int`,
    /// float → `float`, diverging → `unit`. Returns how many general
    /// variables stay unbound (E0282 for the caller).
    pub fn apply_defaults(&mut self, int: TyId, float: TyId, unit: TyId) {
        for i in 0..self.vars.len() {
            if self.vars[i].val.is_none() {
                match self.vars[i].kind {
                    VarKind::Int => self.vars[i].val = Some(int),
                    VarKind::Float => self.vars[i].val = Some(float),
                    VarKind::Diverging => self.vars[i].val = Some(unit),
                    VarKind::Gen => {}
                }
            }
        }
    }

    /// Whether `t` mentions a variable at all, bound or not.
    pub fn mentions_var(tcx: &Tcx, t: TyId) -> bool {
        if is_var(t) {
            return true;
        }
        match tcx.kind(t) {
            TyKind::Tuple(xs) | TyKind::Adt(_, xs) | TyKind::FnDef(_, xs) | TyKind::Closure(_, xs) | TyKind::Dyn(_, xs) => xs.iter().any(|&x| Self::mentions_var(tcx, x)),
            TyKind::Array(x, n) => (LENV..LENP).contains(n) || Self::mentions_var(tcx, *x),
            TyKind::Ref(_, x) | TyKind::RawPtr(_, x) | TyKind::Slice(x) => Self::mentions_var(tcx, *x),
            TyKind::FnPtr(xs, r) => xs.iter().any(|&x| Self::mentions_var(tcx, x)) || Self::mentions_var(tcx, *r),
            _ => false,
        }
    }

    /// `t` with every variable replaced by its value; an unbound general
    /// variable becomes `fallback`.
    pub fn resolve(&self, tcx: &mut Tcx, t: TyId, fallback: TyId) -> TyId {
        let t = self.shallow(t);
        if is_var(t) {
            return fallback;
        }
        if !Self::mentions_var(tcx, t) {
            return t;
        }
        let k = tcx.kind(t).clone();
        let k = match k {
            TyKind::Tuple(xs) => TyKind::Tuple(xs.iter().map(|&x| self.resolve(tcx, x, fallback)).collect()),
            TyKind::Adt(a, xs) => TyKind::Adt(a, xs.iter().map(|&x| self.resolve(tcx, x, fallback)).collect()),
            TyKind::Dyn(a, xs) => TyKind::Dyn(a, xs.iter().map(|&x| self.resolve(tcx, x, fallback)).collect()),
            TyKind::FnDef(f, xs) => TyKind::FnDef(f, xs.iter().map(|&x| self.resolve(tcx, x, fallback)).collect()),
            TyKind::Closure(c, xs) => TyKind::Closure(c, xs.iter().map(|&x| self.resolve(tcx, x, fallback)).collect()),
            TyKind::Ref(m, x) => TyKind::Ref(m, self.resolve(tcx, x, fallback)),
            TyKind::RawPtr(m, x) => TyKind::RawPtr(m, self.resolve(tcx, x, fallback)),
            TyKind::Array(x, n) => TyKind::Array(self.resolve(tcx, x, fallback), self.len(tcx, n).unwrap_or(n)),
            TyKind::Slice(x) => TyKind::Slice(self.resolve(tcx, x, fallback)),
            TyKind::FnPtr(xs, r) => {
                let xs = xs.iter().map(|&x| self.resolve(tcx, x, fallback)).collect();
                TyKind::FnPtr(xs, self.resolve(tcx, r, fallback))
            }
            other => other,
        };
        tcx.intern(k)
    }
}
