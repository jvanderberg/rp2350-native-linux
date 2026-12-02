//! Constant evaluation (plan 3.4): `const` and `static` initializers, array
//! lengths and enum discriminants. Integers, floats, bool, char, `&str`,
//! and tuples, arrays and structs of those. A const is evaluated once, on
//! first use, from its lazy body parsed into an arena of its own.

use alloc::vec::Vec;

use super::*;
use crate::syntax::ast::{self, Ast, BinOp as AB, ExprKind, LitKind, Suffix, UnOp as AU};
use crate::syntax::lit;
use crate::ty::{AdtKind, DataVal, FnDef, FnKind};

/// A constant value. Its type is known from context.
#[derive(Clone, Debug, PartialEq)]
pub enum CVal {
    /// Integers (the value, in range of its type), bool and char are
    /// separate.
    Int(i128),
    Float(f64),
    Bool(bool),
    Char(u32),
    Str(DataId),
    /// A tuple, array or struct: its fields or elements. `()` is empty.
    Agg(Vec<CVal>),
    /// An enum variant and its fields.
    Variant(u32, Vec<CVal>),
    /// `&x` (G58): the address of x's own static data, with its length
    /// for a slice (`&[1, 2]` at `&[u8]`).
    Ref(DataId, Option<u32>),
}

/// The range of an integer type.
pub fn int_range(it: IntTy) -> (i128, i128) {
    let bits = it.size() * 8;
    if it.signed() {
        (-(1i128 << (bits - 1)), (1i128 << (bits - 1)) - 1)
    } else {
        (0, (1i128 << bits) - 1)
    }
}

/// `v` wrapped into the range of `it` (two's complement).
pub fn wrap(v: i128, it: IntTy) -> i128 {
    let bits = it.size() * 8;
    let m = (v as u128) & ((1u128 << bits) - 1);
    if it.signed() && m >> (bits - 1) != 0 {
        (m as i128) - (1i128 << bits)
    } else {
        m as i128
    }
}

/// The bits of an integer of type `it`, zero-extended (ConstKind::Int).
pub fn int_bits(v: i128, it: IntTy) -> u64 {
    let bits = it.size() * 8;
    ((v as u128) & ((1u128 << bits) - 1)) as u64
}

/// The type of an integer literal suffix; None for float suffixes.
pub fn suffix_int(s: Suffix) -> Option<IntTy> {
    Some(match s {
        Suffix::U8 => IntTy::U8,
        Suffix::U16 => IntTy::U16,
        Suffix::U32 => IntTy::U32,
        Suffix::U64 => IntTy::U64,
        Suffix::Usize => IntTy::Usize,
        Suffix::I8 => IntTy::I8,
        Suffix::I16 => IntTy::I16,
        Suffix::I32 => IntTy::I32,
        Suffix::I64 => IntTy::I64,
        Suffix::Isize => IntTy::Isize,
        _ => return None,
    })
}

struct Cx {
    scope: ScopeId,
    self_ty: Option<TyId>,
    file: FileId,
}

impl Sema {
    pub fn lit_text(&self, file: FileId, sp: Sp) -> &[u8] {
        let src = &self.srcs[file.0 as usize];
        &src[(sp.lo as usize).min(src.len())..(sp.hi as usize).min(src.len())]
    }

    /// The value of const `c`, evaluating it if needed.
    pub fn const_value(&mut self, c: ConstId) -> Option<CVal> {
        match &self.consts[c.0 as usize].val {
            CState::Done(v) => return Some(v.clone()),
            CState::Failed => return None,
            CState::Busy => {
                let ci = &self.consts[c.0 as usize];
                let (file, sp) = (ci.file, ci.sp);
                let m = cat(&["cycle detected when const-evaluating `", self.sy.str(ci.name), "`"]);
                self.error(file, sp, Some("E0391"), m);
                self.consts[c.0 as usize].val = CState::Failed;
                return None;
            }
            CState::Todo => {}
        }
        self.consts[c.0 as usize].val = CState::Busy;
        let ci = &self.consts[c.0 as usize];
        let (body, file, scope, self_ty, ty) = (ci.body, ci.file, ci.scope, ci.self_ty, ci.ty);
        let Some(body) = body else {
            self.consts[c.0 as usize].val = CState::Failed;
            return None;
        };
        let mut ast = Ast::new();
        let src = core::mem::take(&mut self.srcs[file.0 as usize]);
        let e = crate::syntax::parse_body(&src, body, file, self.opts.edition, &mut ast, &mut self.sy, &mut self.diags);
        self.srcs[file.0 as usize] = src;
        let v = self.eval_in(&ast, e, scope, self_ty, file, ty);
        if self.const_defer == 2 {
            // unsupported, unused so far: evaluated again (and reported) on a use
            self.consts[c.0 as usize].val = CState::Todo;
            return None;
        }
        if !matches!(self.consts[c.0 as usize].val, CState::Failed) {
            self.consts[c.0 as usize].val = match &v {
                Some(v) => CState::Done(v.clone()),
                None => CState::Failed,
            };
        }
        v
    }

    /// Static `c`'s data (DataDef::Static), made on first use.
    pub fn static_data(&mut self, c: ConstId) -> DataId {
        if let Some(d) = self.consts[c.0 as usize].data {
            return d;
        }
        let ty = self.consts[c.0 as usize].ty;
        // (G242: one with a run-time initializer is zeros until then)
        let init = self.const_init(c);
        let val = match init.is_none().then(|| self.const_value(c)).flatten() {
            Some(v) => self.data_val(&v, ty),
            None => DataVal::Zst,
        };
        let d = self.tcx.add_data(DataDef::Static { ty, val });
        // (G257: and one not Copy may hold an UnsafeCell: an atomic's)
        if self.consts[c.0 as usize].mutable || init.is_some() || !self.tcx.is_copy(ty) {
            self.tcx.mut_data.push(d);
        }
        self.consts[c.0 as usize].data = Some(d);
        d
    }

    /// G242: const (or static) `c` as a fn computing its value, when that
    /// needs a call (a `const fn`'s, or any other): its initializer is the
    /// fn's body, checked and built as a fn's, called at each use of a
    /// const and before `main` for a static. Made once; None when its value
    /// is a constant (or has an error, reported by `const_value`).
    pub fn const_init(&mut self, c: ConstId) -> Option<FnId> {
        let ci = &self.consts[c.0 as usize];
        if ci.init.is_some() || ci.self_ty.is_some_and(|t| crate::sema::mono::has_param(&self.tcx, t)) {
            return ci.init;
        }
        let d = core::mem::replace(&mut self.const_defer, 1);
        let v = self.const_value(c);
        if core::mem::replace(&mut self.const_defer, d) != 2 || v.is_some() {
            return None;
        }
        let ci = &self.consts[c.0 as usize];
        let (name, ty, body, file, scope, self_ty, sp) = (ci.name, ci.ty, ci.body, ci.file, ci.scope, ci.self_ty, ci.sp);
        let symbol = self.unique_symbol(&cat(&["rs.const.", self.sy.str(name)]));
        let regions = crate::sema::rt::fresh_regions(&self.tcx, &[], ty);
        self.tcx.fns.push(FnDef { name, symbol, kind: FnKind::Local, params: Vec::new(), ret: ty, diverges: false, regions, span: sp, file, generics: 0, copy_params: 0, instance_of: None });
        self.fninfo.push(FnInfo { src: FnSrc::User, body, file, scope, params: Vec::new(), self_ty, lts: None, parent_generics: 0, bounds: Vec::new() });
        let f = FnId(self.tcx.fns.len() as u32 - 1);
        self.queue.push(f);
        self.consts[c.0 as usize].init = Some(f);
        Some(f)
    }

    /// A constant's value as a static's (by `ty`'s structure).
    fn data_val(&mut self, v: &CVal, ty: TyId) -> DataVal {
        match (v, self.kind(ty).clone()) {
            (CVal::Int(x), TyKind::Int(it)) => DataVal::Int(int_bits(*x, it)),
            (CVal::Bool(b), _) => DataVal::Int(*b as u64),
            (CVal::Char(c), _) => DataVal::Int(*c as u64),
            (CVal::Float(f), TyKind::Float(crate::ty::FloatTy::F32)) => DataVal::Float((*f as f32).to_bits() as u64),
            (CVal::Float(f), _) => DataVal::Float(f.to_bits()),
            (CVal::Str(d), _) => DataVal::Str(*d),
            (CVal::Ref(d, None), _) => DataVal::Ref(*d),
            (CVal::Ref(d, Some(n)), _) => DataVal::Agg(alloc::vec![DataVal::Ref(*d), DataVal::Int(*n as u64)]),
            (CVal::Agg(xs), TyKind::Tuple(ts)) => DataVal::Agg(xs.iter().zip(ts.iter()).map(|(x, &t)| self.data_val(x, t)).collect()),
            (CVal::Agg(xs), TyKind::Array(e, _)) => DataVal::Agg(xs.iter().map(|x| self.data_val(x, e)).collect()),
            (CVal::Agg(xs), TyKind::Adt(a, args)) => DataVal::Agg(xs.iter().enumerate().map(|(i, x)| {
                let ft = self.tcx.field_ty(a, &args, 0, i as u32);
                self.data_val(x, ft)
            }).collect()),
            (CVal::Variant(k, xs), TyKind::Adt(a, args)) => DataVal::Variant(*k, xs.iter().enumerate().map(|(i, x)| {
                let ft = self.tcx.field_ty(a, &args, *k, i as u32);
                self.data_val(x, ft)
            }).collect()),
            _ => DataVal::Zst,
        }
    }

    /// Evaluates `e` (in `ast`) as a constant of type `ty`.
    pub fn eval_in(&mut self, ast: &Ast, e: ast::ExprId, scope: ScopeId, self_ty: Option<TyId>, file: FileId, ty: TyId) -> Option<CVal> {
        let cx = Cx { scope, self_ty, file };
        let (v, t) = self.ev(ast, e, &cx, Some(ty))?;
        if t != ty {
            self.const_mismatch(file, ast[e].sp, ty, t);
            return None;
        }
        Some(v)
    }

    #[inline(never)]
    fn const_mismatch(&mut self, file: FileId, sp: Sp, exp: TyId, found: TyId) {
        let m = cat(&["mismatched types: expected `", &self.ty_str(exp), "`, found `", &self.ty_str(found), "`"]);
        self.error(file, sp, Some("E0308"), m);
    }

    fn cerr(&mut self, cx: &Cx, sp: Sp, msg: &str) -> Option<(CVal, TyId)> {
        self.error(cx.file, sp, Some("E0080"), cat(&["evaluation of constant value failed: ", msg]));
        None
    }

    fn ev(&mut self, ast: &Ast, e: ast::ExprId, cx: &Cx, exp: Option<TyId>) -> Option<(CVal, TyId)> {
        let ex = ast[e];
        let sp = ex.sp;
        match ex.kind {
            ExprKind::Paren(x) => self.ev(ast, x, cx, exp),
            ExprKind::Block(b, None) => {
                let blk = ast[b];
                match blk.tail {
                    Some(t) if blk.stmts.len == 0 => self.ev(ast, t, cx, exp),
                    _ => {
                        self.unsupported(cx.file, sp, "this block in a constant");
                        None
                    }
                }
            }
            ExprKind::Lit(l) => {
                let neg = core::mem::take(&mut self.const_neg);
                self.ev_lit(l, sp, cx, exp, neg)
            }
            ExprKind::Unary(op, x) => {
                // `-128i8`: the literal may be one past the maximum
                self.const_neg = op == AU::Neg && matches!(ast[x].kind, ExprKind::Lit(_));
                let (v, t) = self.ev(ast, x, cx, exp)?;
                let ti = match *self.kind(t) {
                    TyKind::Int(it) => Some(it),
                    _ => None,
                };
                match (op, v, ti) {
                    (AU::Neg, CVal::Int(v), Some(it)) if it.signed() => {
                        let r = -v;
                        if r > int_range(it).1 {
                            return self.cerr(cx, sp, "attempt to negate with overflow");
                        }
                        Some((CVal::Int(r), t))
                    }
                    (AU::Neg, CVal::Float(f), _) => Some((CVal::Float(-f), t)),
                    (AU::Not, CVal::Bool(b), _) => Some((CVal::Bool(!b), t)),
                    (AU::Not, CVal::Int(v), Some(it)) => Some((CVal::Int(wrap(!v, it)), t)),
                    _ => {
                        let m = cat(&["cannot apply this unary operator to type `", &self.ty_str(t), "`"]);
                        self.error(cx.file, sp, Some("E0600"), m);
                        None
                    }
                }
            }
            ExprKind::Binary(op, a, b) => self.ev_binary(ast, op, a, b, sp, cx, exp),
            ExprKind::Cast(x, ty) => {
                let to = self.resolve_ty(ast, ty, cx.scope, cx.self_ty, cx.file, None);
                let hint = match self.kind(to) {
                    TyKind::Int(_) => Some(to),
                    _ => None,
                };
                let (v, from) = self.ev(ast, x, cx, hint)?;
                let tk = match *self.kind(to) {
                    TyKind::Int(it) => TyKind::Int(it),
                    TyKind::Float(f) => TyKind::Float(f),
                    TyKind::Char => TyKind::Char,
                    _ => TyKind::Never,
                };
                let r = match (v, tk) {
                    (CVal::Int(v), TyKind::Int(it)) => CVal::Int(wrap(v, it)),
                    (CVal::Bool(b), TyKind::Int(it)) => CVal::Int(wrap(b as i128, it)),
                    (CVal::Char(c), TyKind::Int(it)) => CVal::Int(wrap(c as i128, it)),
                    (CVal::Int(v), TyKind::Char) if from == self.p.u8_ => CVal::Char(v as u32),
                    (CVal::Int(v), TyKind::Float(FloatTy::F32)) => CVal::Float(v as f32 as f64),
                    (CVal::Int(v), TyKind::Float(FloatTy::F64)) => CVal::Float(v as f64),
                    (CVal::Float(f), TyKind::Float(FloatTy::F32)) => CVal::Float(f as f32 as f64),
                    (CVal::Float(f), TyKind::Float(FloatTy::F64)) => CVal::Float(f),
                    (CVal::Float(f), TyKind::Int(it)) => {
                        let (lo, hi) = int_range(it);
                        CVal::Int(if f.is_nan() { 0 } else if f <= lo as f64 { lo } else if f >= hi as f64 { hi } else { f as i128 })
                    }
                    (CVal::Variant(v, _), TyKind::Int(it)) => match *self.kind(from) {
                        TyKind::Adt(a, _) => CVal::Int(wrap(self.tcx.adt(a).variants[v as usize].discr as i128, it)),
                        _ => return None,
                    },
                    _ => {
                        let m = cat(&["non-primitive cast: `", &self.ty_str(from), "` as `", &self.ty_str(to), "`"]);
                        self.error(cx.file, sp, Some("E0605"), m);
                        return None;
                    }
                };
                Some((r, to))
            }
            ExprKind::Path(p) => {
                let d = self.resolve_path(ast, p, cx.scope, Ns::Value, cx.self_ty, cx.file, true)?;
                match d {
                    Def::Const(c) => {
                        let v = self.const_value(c)?;
                        Some((v, self.consts[c.0 as usize].ty))
                    }
                    Def::Variant(a, v) => {
                        let args = self.const_adt_args(a, exp);
                        let t = self.ty(TyKind::Adt(a, args));
                        if self.adtinfo[a.0 as usize].ctors[v as usize] != CtorKind::Unit {
                            self.unsupported(cx.file, sp, "a constructor as a value in a constant");
                            return None;
                        }
                        let val = if self.tcx.adt(a).kind == AdtKind::Enum { CVal::Variant(v, Vec::new()) } else { CVal::Agg(Vec::new()) };
                        Some((val, t))
                    }
                    Def::Prim(_) => {
                        self.unsupported(cx.file, sp, "a const generic parameter as a value");
                        None
                    }
                    _ => {
                        self.error(cx.file, sp, Some("E0435"), String::from("attempt to use a non-constant value in a constant"));
                        None
                    }
                }
            }
            ExprKind::Call(f, args) => {
                let ExprKind::Path(p) = ast[f].kind else {
                    self.unsupported(cx.file, sp, "a function call in a constant");
                    return None;
                };
                match self.resolve_path(ast, p, cx.scope, Ns::Value, cx.self_ty, cx.file, true)? {
                    Def::Variant(a, v) => {
                        let targs = self.const_adt_args(a, exp);
                        let nf = self.tcx.adt(a).variants[v as usize].fields.len();
                        let args: Vec<ast::ExprId> = ast.list(args).to_vec();
                        if args.len() != nf {
                            self.error(cx.file, sp, Some("E0061"), String::from("this constructor takes a different number of arguments"));
                            return None;
                        }
                        let mut vals = Vec::new();
                        let mut targs = targs;
                        for (i, &x) in args.iter().enumerate() {
                            let declared = self.tcx.adt(a).variants[v as usize].fields[i].ty;
                            let (val, _) = self.ev_field(ast, x, cx, declared, &mut targs)?;
                            vals.push(val);
                        }
                        let t = self.ty(TyKind::Adt(a, targs));
                        let val = if self.tcx.adt(a).kind == AdtKind::Enum { CVal::Variant(v, vals) } else { CVal::Agg(vals) };
                        Some((val, t))
                    }
                    _ => {
                        self.unsupported(cx.file, sp, "a function call in a constant");
                        None
                    }
                }
            }
            ExprKind::Tuple(l) => {
                let xs: Vec<ast::ExprId> = ast.list(l).to_vec();
                let exps: Vec<TyId> = match exp.map(|t| self.kind(t)) {
                    Some(TyKind::Tuple(ts)) if ts.len() == xs.len() => ts.clone(),
                    _ => Vec::new(),
                };
                let mut vals = Vec::new();
                let mut tys = Vec::new();
                for (i, &x) in xs.iter().enumerate() {
                    let (v, t) = self.ev(ast, x, cx, exps.get(i).copied())?;
                    vals.push(v);
                    tys.push(t);
                }
                let t = self.ty(TyKind::Tuple(tys));
                Some((CVal::Agg(vals), t))
            }
            ExprKind::Array(l) => {
                let xs: Vec<ast::ExprId> = ast.list(l).to_vec();
                let mut el = match exp.map(|t| self.kind(t)) {
                    Some(&TyKind::Array(t, _)) => Some(t),
                    _ => None,
                };
                let mut vals = Vec::new();
                for &x in xs.iter() {
                    let (v, t) = self.ev(ast, x, cx, el)?;
                    if el.is_some() && el != Some(t) {
                        return self.cerr(cx, ast[x].sp, "array elements of different types");
                    }
                    el = Some(t);
                    vals.push(v);
                }
                let Some(el) = el else {
                    self.error(cx.file, sp, Some("E0282"), String::from("type annotations needed"));
                    return None;
                };
                let t = self.ty(TyKind::Array(el, vals.len() as u32));
                Some((CVal::Agg(vals), t))
            }
            ExprKind::Repeat(x, n) => {
                let el = match exp.map(|t| self.kind(t)) {
                    Some(&TyKind::Array(t, _)) => Some(t),
                    _ => None,
                };
                let (v, t) = self.ev(ast, x, cx, el)?;
                let usz = self.p.usize_;
                let (nv, _) = self.ev(ast, n, cx, Some(usz))?;
                let CVal::Int(nv) = nv else { return None };
                let mut vals = Vec::new();
                for _ in 0..nv {
                    vals.push(v.clone());
                }
                let t = self.ty(TyKind::Array(t, nv as u32));
                Some((CVal::Agg(vals), t))
            }
            ExprKind::Struct(p, fields, None) => {
                let (a, var) = match self.resolve_path(ast, p, cx.scope, Ns::Type, cx.self_ty, cx.file, true) {
                    Some(Def::Adt(a)) if self.tcx.adt(a).kind == AdtKind::Struct => (a, None),
                    Some(Def::Variant(a, v)) => (a, Some(v)),
                    Some(Def::Adt(_)) => {
                        self.unsupported(cx.file, sp, "this struct literal in a constant");
                        return None;
                    }
                    _ => return None,
                };
                let vi = var.unwrap_or(0) as usize;
                let nf = self.tcx.adt(a).variants[vi].fields.len();
                let mut targs = self.const_adt_args(a, exp);
                let mut vals: Vec<Option<CVal>> = alloc::vec![None; nf];
                for fi in ast.list(fields).to_vec() {
                    let idx = match fi.name {
                        ast::Member::Named(n) => self.tcx.adt(a).variants[vi].fields.iter().position(|f| f.name == Some(n)),
                        ast::Member::Index(i) => Some(i as usize).filter(|&i| i < nf),
                    };
                    let Some(idx) = idx else {
                        self.error(cx.file, fi.sp, Some("E0560"), String::from("struct has no field with this name"));
                        return None;
                    };
                    let declared = self.tcx.adt(a).variants[vi].fields[idx].ty;
                    let (v, _) = self.ev_field(ast, fi.expr, cx, declared, &mut targs)?;
                    vals[idx] = Some(v);
                }
                if vals.iter().any(|v| v.is_none()) {
                    self.error(cx.file, sp, Some("E0063"), String::from("missing fields in struct literal"));
                    return None;
                }
                if targs.iter().any(|&t| t == self.p.never) {
                    self.error(cx.file, sp, Some("E0282"), String::from("type annotations needed"));
                    return None;
                }
                let t = self.ty(TyKind::Adt(a, targs));
                let vals: Vec<CVal> = vals.into_iter().map(|v| v.unwrap_or(CVal::Bool(false))).collect();
                Some((if let Some(v) = var { CVal::Variant(v, vals) } else { CVal::Agg(vals) }, t))
            }
            ExprKind::Ref(ast::Mutability::Not, x) => {
                let inner = match exp.map(|t| self.kind(t)) {
                    Some(&TyKind::Ref(_, t)) => Some(t),
                    _ => None,
                };
                // (`&[..]` at a slice type: an array, of the slice's elements)
                let slice = inner.and_then(|t| match *self.kind(t) {
                    TyKind::Slice(e) => Some(e),
                    _ => None,
                });
                let hint = slice.map(|e| self.ty(TyKind::Array(e, 0))).or(inner);
                let (v, t) = self.ev(ast, x, cx, hint)?;
                if t == self.p.str_ref {
                    return Some((v, t));
                }
                // G58: x's value as static data of its own
                let val = self.data_val(&v, t);
                let d = self.tcx.add_data(DataDef::Static { ty: t, val });
                let (n, t) = match (slice, self.kind(t)) {
                    (Some(e), &TyKind::Array(e2, n)) if e == e2 => (Some(n), self.ty(TyKind::Slice(e))),
                    _ => (None, t),
                };
                Some((CVal::Ref(d, n), self.ty(TyKind::Ref(Mutbl::Not, t))))
            }
            ExprKind::Index(base, idx) => {
                let (bv, bt) = self.ev(ast, base, cx, None)?;
                let usz = self.p.usize_;
                let (iv, _) = self.ev(ast, idx, cx, Some(usz))?;
                let el = match *self.kind(bt) {
                    TyKind::Array(el, _) => Some(el),
                    _ => None,
                };
                match (bv, iv, el) {
                    (CVal::Agg(vs), CVal::Int(i), Some(el)) => match vs.get(i as usize) {
                        Some(v) => Some((v.clone(), el)),
                        None => self.cerr(cx, sp, "index out of bounds"),
                    },
                    _ => {
                        self.unsupported(cx.file, sp, "this index in a constant");
                        None
                    }
                }
            }
            ExprKind::Field(base, m) => {
                let (bv, bt) = self.ev(ast, base, cx, None)?;
                let f = match (m, self.kind(bt)) {
                    (ast::Member::Index(i), TyKind::Tuple(ts)) => ts.get(i as usize).map(|&t| (i as usize, t)),
                    (ast::Member::Named(n), &TyKind::Adt(a, ref args)) if self.tcx.adt(a).kind == AdtKind::Struct => {
                        let args = args.clone();
                        self.tcx.adt(a).variants[0].fields.iter().position(|f| f.name == Some(n)).map(|i| (i, self.tcx.field_ty(a, &args, 0, i as u32)))
                    }
                    _ => None,
                };
                let Some((idx, ft)) = f else { return self.cerr(cx, sp, "no such field") };
                match bv {
                    CVal::Agg(vs) => Some((vs[idx].clone(), ft)),
                    _ => None,
                }
            }
            _ => {
                self.unsupported(cx.file, sp, "this expression in a constant");
                None
            }
        }
    }

    /// Generic arguments for an ADT in a constant: from the expected type,
    /// else `!` placeholders that the fields fill in.
    /// A field (or ctor argument) `x` of an ADT at `targs`, declared
    /// `declared`: expected at the arguments known so far (`never` is an
    /// unknown one), whose value's type then decides the unknown ones.
    fn ev_field(&mut self, ast: &Ast, x: ast::ExprId, cx: &Cx, declared: TyId, targs: &mut Vec<TyId>) -> Option<(CVal, TyId)> {
        let exp = if self.mentions_unknown(declared, targs) { None } else { Some(self.tcx.subst(declared, targs)) };
        let (val, t) = self.ev(ast, x, cx, exp)?;
        if let Some(e) = exp.filter(|&e| e != t) {
            self.const_mismatch(cx.file, ast[x].sp, e, t);
            return None;
        }
        self.fill_args(declared, t, targs);
        Some((val, t))
    }

    /// Whether `decl` names a parameter whose argument is still unknown.
    fn mentions_unknown(&self, decl: TyId, targs: &[TyId]) -> bool {
        match self.kind(decl) {
            TyKind::Param(n) => targs.get(*n as usize).is_none_or(|&t| t == self.p.never),
            TyKind::Adt(_, xs) | TyKind::Tuple(xs) => xs.iter().any(|&x| self.mentions_unknown(x, targs)),
            TyKind::Array(e, _) | TyKind::Slice(e) | TyKind::Ref(_, e) | TyKind::RawPtr(_, e) => self.mentions_unknown(*e, targs),
            _ => false,
        }
    }

    /// The unknown arguments that matching `decl` against `actual` decides.
    fn fill_args(&mut self, decl: TyId, actual: TyId, targs: &mut Vec<TyId>) {
        match (self.kind(decl).clone(), self.kind(actual).clone()) {
            (TyKind::Param(n), _) => {
                if targs.get(n as usize) == Some(&self.p.never) {
                    targs[n as usize] = actual;
                }
            }
            (TyKind::Adt(a, ds), TyKind::Adt(b, xs)) if a == b => ds.iter().zip(xs.iter()).for_each(|(&d, &x)| self.fill_args(d, x, targs)),
            (TyKind::Tuple(ds), TyKind::Tuple(xs)) => ds.iter().zip(xs.iter()).for_each(|(&d, &x)| self.fill_args(d, x, targs)),
            (TyKind::Array(d, _), TyKind::Array(x, _)) | (TyKind::Slice(d), TyKind::Slice(x)) | (TyKind::Ref(_, d), TyKind::Ref(_, x)) => self.fill_args(d, x, targs),
            _ => {}
        }
    }

    fn const_adt_args(&mut self, a: AdtId, exp: Option<TyId>) -> Vec<TyId> {
        if let Some(t) = exp {
            if let TyKind::Adt(b, args) = self.kind(t) {
                if *b == a {
                    return args.clone();
                }
            }
        }
        alloc::vec![self.p.never; self.tcx.adts[a.0 as usize].generics as usize]
    }

    /// A literal's value; `neg`: under a unary `-`.
    fn ev_lit(&mut self, l: ast::Lit, sp: Sp, cx: &Cx, exp: Option<TyId>, neg: bool) -> Option<(CVal, TyId)> {
        let text: Vec<u8> = self.lit_text(cx.file, sp).to_vec();
        let exp_kind = match exp.filter(|t| !crate::sema::infer::is_var(*t)).map(|t| self.kind(t)) {
            Some(&TyKind::Int(it)) => TyKind::Int(it),
            Some(&TyKind::Float(f)) => TyKind::Float(f),
            _ => TyKind::Never,
        };
        match l.kind {
            LitKind::Int if matches!(l.suffix, Suffix::F32 | Suffix::F64) => {
                let (t, f) = if l.suffix == Suffix::F32 {
                    (self.p.f32_, lit::float_value_f32(&text, l.suffix) as f64)
                } else {
                    (self.p.f64_, lit::float_value(&text, l.suffix))
                };
                Some((CVal::Float(f), t))
            }
            LitKind::Int => {
                let it = match suffix_int(l.suffix) {
                    Some(it) => it,
                    None => match exp_kind {
                        TyKind::Int(it) => it,
                        _ if matches!(l.suffix, Suffix::U128 | Suffix::I128) => {
                            self.unsupported(cx.file, sp, "a 128-bit integer");
                            return None;
                        }
                        _ => IntTy::I32,
                    },
                };
                let mut v = lit::int_value(&text).unwrap_or(u128::MAX) as i128;
                // rustc's overflowing_literals (an error by default), as
                // typeck's for a body's literals; allowed, the literal wraps
                if v as u128 > int_range(it).1 as u128 + neg as u128 {
                    if !self.allow_lit_overflow {
                        self.error(cx.file, sp, None, cat(&["literal out of range for `", crate::sema::int_name(it), "`"]));
                        return None;
                    }
                    v = wrap(v, it);
                }
                Some((CVal::Int(v), self.int_of(it)))
            }
            LitKind::Float => {
                let t = match (l.suffix, exp_kind) {
                    (Suffix::F32, _) => self.p.f32_,
                    (Suffix::None, TyKind::Float(FloatTy::F32)) => self.p.f32_,
                    _ => self.p.f64_,
                };
                // an f32 is rounded once, to f32 (not to f64, then to f32)
                let f = if t == self.p.f32_ { lit::float_value_f32(&text, l.suffix) as f64 } else { lit::float_value(&text, l.suffix) };
                Some((CVal::Float(f), t))
            }
            LitKind::Bool(b) => Some((CVal::Bool(b), self.p.bool_)),
            LitKind::Char => Some((CVal::Char(lit::char_value(&text)), self.p.char_)),
            LitKind::Byte => Some((CVal::Int(lit::char_value(&text) as i128), self.p.u8_)),
            LitKind::Str => {
                let mut out = Vec::new();
                lit::str_value(&text, &mut out);
                let d = self.str_data(&out);
                Some((CVal::Str(d), self.p.str_ref))
            }
            // G58: `b".."`, a `&[u8; N]` (a `&[u8]` where one is expected)
            // of static data of its own, as `&[..]`'s
            LitKind::ByteStr => {
                let mut out = Vec::new();
                lit::str_value(&text, &mut out);
                let (u8_, n) = (self.p.u8_, out.len() as u32);
                let at = self.ty(TyKind::Array(u8_, n));
                let val = self.data_val(&CVal::Agg(out.iter().map(|&b| CVal::Int(b as i128)).collect()), at);
                let d = self.tcx.add_data(DataDef::Static { ty: at, val });
                let sl = matches!(exp.map(|t| self.kind(t).clone()), Some(TyKind::Ref(_, x)) if matches!(self.kind(x), TyKind::Slice(_)));
                let t = if sl { self.ty(TyKind::Slice(u8_)) } else { at };
                Some((CVal::Ref(d, sl.then_some(n)), self.ty(TyKind::Ref(Mutbl::Not, t))))
            }
            LitKind::CStr => {
                self.unsupported(cx.file, sp, "a byte string in a constant");
                None
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn ev_binary(&mut self, ast: &Ast, op: AB, a: ast::ExprId, b: ast::ExprId, sp: Sp, cx: &Cx, exp: Option<TyId>) -> Option<(CVal, TyId)> {
        let cmp = matches!(op, AB::Eq | AB::Ne | AB::Lt | AB::Le | AB::Gt | AB::Ge);
        let logic = matches!(op, AB::And | AB::Or);
        let shift = matches!(op, AB::Shl | AB::Shr);
        let (va, ta) = self.ev(ast, a, cx, if cmp || logic { None } else { exp })?;
        let (vb, tb) = self.ev(ast, b, cx, if shift { None } else { Some(ta) })?;
        if !shift && ta != tb {
            self.const_mismatch(cx.file, ast[b].sp, ta, tb);
            return None;
        }
        let bt = self.p.bool_;
        if cmp {
            use core::cmp::Ordering::*;
            let ord = match (&va, &vb) {
                (CVal::Int(x), CVal::Int(y)) => x.partial_cmp(y),
                (CVal::Float(x), CVal::Float(y)) => x.partial_cmp(y),
                (CVal::Bool(x), CVal::Bool(y)) => x.partial_cmp(y),
                (CVal::Char(x), CVal::Char(y)) => x.partial_cmp(y),
                _ => {
                    self.unsupported(cx.file, sp, "this operation in a constant");
                    return None;
                }
            };
            let r = match op {
                AB::Eq => ord == Some(Equal),
                AB::Ne => ord != Some(Equal),
                AB::Lt => ord == Some(Less),
                AB::Le => matches!(ord, Some(Less | Equal)),
                AB::Gt => ord == Some(Greater),
                _ => matches!(ord, Some(Greater | Equal)),
            };
            return Some((CVal::Bool(r), bt));
        }
        match (va, vb) {
            (CVal::Int(x), CVal::Int(y)) => {
                let TyKind::Int(it) = *self.kind(ta) else { return None };
                let (lo, hi) = int_range(it);
                let r = match op {
                    AB::Add => x + y,
                    AB::Sub => x - y,
                    AB::Mul | AB::Div | AB::Rem => {
                        if y == 0 && op != AB::Mul {
                            return self.cerr(cx, sp, "attempt to divide by zero");
                        }
                        // in 64 bits: each operand is in its type's range
                        let r = if it.signed() {
                            let (a, b) = (x as i64, y as i64);
                            match op { AB::Mul => a.checked_mul(b), AB::Div => a.checked_div(b), _ => a.checked_rem(b) }.map(|v| v as i128)
                        } else {
                            let (a, b) = (x as u64, y as u64);
                            match op { AB::Mul => a.checked_mul(b), AB::Div => a.checked_div(b), _ => a.checked_rem(b) }.map(|v| v as i128)
                        };
                        r.unwrap_or(i128::MAX)
                    }
                    AB::BitAnd => wrap(x & y, it),
                    AB::BitOr => wrap(x | y, it),
                    AB::BitXor => wrap(x ^ y, it),
                    AB::Shl | AB::Shr => {
                        let bits = (it.size() * 8) as i128;
                        if !(0..bits).contains(&y) {
                            return self.cerr(cx, sp, "attempt to shift with overflow");
                        }
                        if op == AB::Shl { wrap(x << y, it) } else { x >> y }
                    }
                    _ => return self.cerr(cx, sp, "`&&` on integers"),
                };
                if r < lo || r > hi {
                    return self.cerr(cx, sp, "attempt to compute with overflow");
                }
                Some((CVal::Int(r), ta))
            }
            (CVal::Float(x), CVal::Float(y)) => {
                let f32_ = ta == self.p.f32_;
                let r = match op {
                    AB::Add => x + y,
                    AB::Sub => x - y,
                    AB::Mul => x * y,
                    AB::Div => x / y,
                    AB::Rem => x % y,
                    _ => return self.cerr(cx, sp, "this operator on floats"),
                };
                Some((CVal::Float(if f32_ { r as f32 as f64 } else { r }), ta))
            }
            (CVal::Bool(x), CVal::Bool(y)) => {
                let r = match op {
                    AB::And | AB::BitAnd => x & y,
                    AB::Or | AB::BitOr => x | y,
                    AB::BitXor => x ^ y,
                    _ => return self.cerr(cx, sp, "this operator on bool"),
                };
                Some((CVal::Bool(r), bt))
            }
            _ => {
                self.unsupported(cx.file, sp, "this operation in a constant");
                None
            }
        }
    }
}
