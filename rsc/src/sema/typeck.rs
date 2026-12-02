//! Type checking of one body: resolves names (locals first, then items),
//! infers types by unification, picks methods by autoderef and autoref,
//! records coercions, and fills [`Tables`] for the IR builder.

use alloc::string::String;
use alloc::vec::Vec;

use super::collect::mutbl;
use super::fmt::{self as sfmt, ArgRef, Count, Piece, Spec};
use super::infer::{is_var, Infer, VarKind};
use super::*;
use crate::syntax::ast::{
    self, Ast, BinOp as AB, BlockId, ExprId, ExprKind, LitKind, MacArgs, Member, PatId, PatKind, StmtKind,
    Suffix, UnOp as AU,
};
use crate::syntax::intern::sym;
use crate::syntax::lit;
use crate::ty::AdtKind;

pub type VarId = u32;

#[derive(Clone, Copy, Debug)]
pub struct VarInfo {
    pub name: Sym,
    pub ty: TyId,
    pub mutable: bool,
    pub sp: Sp,
    /// A binding by reference (`ref x`, or by match ergonomics).
    pub by_ref: Option<Mutbl>,
    /// In scope, the local of the same name it shadows (`Sema::local_head`'s
    /// encoding)
    pub shadows: u32,
}

/// Built-in methods of primitive types.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Builtin {
    /// `str::len`, `[T]::len`
    Len,
    IsEmpty,
    /// `str::as_bytes`
    AsBytes,
    /// `fmt::Formatter::write_str` (as is) and `pad` (with the
    /// formatter's spec: width, fill, alignment, precision)
    WriteStr,
    Pad,
}

/// What a path, call or method call resolved to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Res {
    None,
    Local(VarId),
    Fn(FnId),
    Const(ConstId),
    /// A unit or tuple struct or variant constructor.
    Ctor(AdtId, u32),
    /// `std::process::exit`
    Exit,
    Method(FnId),
    Builtin(Builtin),
    /// A struct or tuple field, by index.
    Field(u32),
    /// A call through an `Fn*` trait (the callee's derefs in its Adjust):
    /// of a closure (None: as its kind says), or of a type parameter by
    /// its bound's kind (`margs`: `[F, args.., Output]`).
    FnTrait(Option<crate::ty::ClosureKind>),
    /// G82: an associated const read through its trait's declaration (a
    /// call, `margs` its arguments: mono picks the impl's).
    ConstFn(FnId),
    /// G153: an impl's const parameter i as a value, a `usize`: built as
    /// `size_of::<[u8; LENP + i]>()`, which mono's substitution sizes.
    ConstParam(u32),
}

/// An adjustment applied to an expression's value: `derefs` derefs, then
/// an autoref, then an unsize (`&[T; N]` to `&[T]`) or a reify (fn item
/// to fn pointer), then `ptr`: a reference (or `*mut T`) to a raw
/// pointer, of the autoref's mutability (a `*mut`'s: `*const`), G24.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Adjust {
    pub derefs: u8,
    /// 0 none, 1 `&`, 2 `&mut`, 3 a two-phase `&mut` (a method receiver)
    pub autoref: u8,
    pub unsize: bool,
    pub reify: bool,
    pub ptr: bool,
    /// to a `dyn` pointer or Box (3.4.4): the target is `margs` at
    /// the expr's index | DYN_KEY
    pub dyn_: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PRes {
    None,
    Binding(VarId),
    Ctor(AdtId, u32),
    Const(ConstId),
}

/// An argument of a format macro.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FmtSrc {
    Expr(ExprId),
    Var(VarId),
    Const(ConstId),
}

/// A resolved piece: arguments are indexes into `FmtPlan::args`.
#[derive(Clone, Debug, PartialEq)]
pub enum FPiece {
    Lit(Vec<u8>),
    Arg { arg: u32, spec: Spec, width: Option<u32>, prec: Option<u32> },
}

#[derive(Clone, Debug, Default)]
pub struct FmtPlan {
    pub pieces: Vec<FPiece>,
    pub args: Vec<FmtSrc>,
}

/// The results of checking one body, indexed by the body arena's ids.
#[derive(Default)]
pub struct Tables {
    pub ty: Vec<TyId>,
    pub res: Vec<Res>,
    pub adj: Vec<Adjust>,
    pub pat_ty: Vec<TyId>,
    pub pat_derefs: Vec<u8>,
    pub pat_res: Vec<PRes>,
    pub vars: Vec<VarInfo>,
    /// By macro index.
    pub fmts: Vec<(u32, FmtPlan)>,
    /// Variables of the parameters, in order (None for `_` and a pattern).
    pub params: Vec<Option<VarId>>,
    /// G77: the parameters that are patterns, (index, pattern).
    pub param_pats: Vec<(u32, PatId)>,
    /// Labels and loops: for each break/continue expr, the loop expr.
    pub targets: Vec<(u32, ExprId)>,
    /// The type arguments of each call of a generic method, by the method
    /// call expr's index (a path call's are in its callee's `FnDef` type).
    pub margs: Vec<(u32, Vec<TyId>)>,
    /// The place expressions used mutably (assigned, `&mut`-borrowed, a
    /// `&mut self` receiver) and those inside them: an overloaded deref
    /// or index there is `deref_mut` (`index_mut`).
    pub muts: Vec<u32>,
    /// The closure expressions (M6).
    pub closures: Vec<ClosureTy>,
}

/// A closure expression's type-check: its signature (resolved by
/// `finish`), the kind a bound forces on it, and its variables, `vars.0..
/// vars.1` (its parameters' and its body's; the rest are outer).
#[derive(Clone, Debug)]
pub struct ClosureTy {
    pub expr: u32,
    pub id: crate::ty::ClosureId,
    pub params: Vec<TyId>,
    pub ret: TyId,
    pub kind: Option<crate::ty::ClosureKind>,
    pub vars: (u32, u32),
    pub is_move: bool,
}

/// The most a reused buffer keeps between bodies (the rest is freed).
pub const SCRATCH_MAX: usize = 64 * 1024;

/// The `margs` key bit of a `for` loop's `Iterator::next` call.
pub const NEXT_KEY: u32 = 1 << 31;
/// The `margs` key bit of an unsizing to `dyn`'s target type.
pub const DYN_KEY: u32 = 1 << 30;

impl Tables {
    /// Drops the buffers grown big (one big body's), keeping small ones.
    pub fn trim(&mut self) {
        fn t<T>(v: &mut Vec<T>) {
            if v.capacity() * core::mem::size_of::<T>() > SCRATCH_MAX {
                *v = Vec::new();
            }
        }
        t(&mut self.ty);
        t(&mut self.res);
        t(&mut self.adj);
        t(&mut self.pat_ty);
        t(&mut self.pat_derefs);
        t(&mut self.pat_res);
        t(&mut self.vars);
        t(&mut self.fmts);
        t(&mut self.params);
        t(&mut self.targets);
        t(&mut self.margs);
        t(&mut self.muts);
        t(&mut self.closures);
    }

    pub fn clear(&mut self) {
        self.ty.clear();
        self.res.clear();
        self.adj.clear();
        self.pat_ty.clear();
        self.pat_derefs.clear();
        self.pat_res.clear();
        self.vars.clear();
        self.fmts.clear();
        self.params.clear();
        self.param_pats.clear();
        self.targets.clear();
        self.margs.clear();
        self.muts.clear();
        self.closures.clear();
    }

    /// Whether place expression `e` is used mutably (`muts`).
    pub fn is_mut(&self, e: ExprId) -> bool {
        self.muts.contains(&(e.index() as u32))
    }
    pub fn ty(&self, e: ExprId) -> TyId {
        self.ty[e.index()]
    }
    pub fn res(&self, e: ExprId) -> Res {
        self.res[e.index()]
    }
    pub fn adj(&self, e: ExprId) -> Adjust {
        self.adj[e.index()]
    }
    pub fn fmt(&self, m: u32) -> Option<&FmtPlan> {
        self.fmts.iter().find(|(i, _)| *i == m).map(|(_, p)| p)
    }
    /// The type arguments of a generic method call (empty if none).
    pub fn margs(&self, e: ExprId) -> &[TyId] {
        self.margs_at(e.index() as u32)
    }

    /// `margs` by key: an expression's index, or a `for` loop's with
    /// NEXT_KEY (its `Iterator::next` call's; the loop's own is its
    /// `IntoIterator::into_iter` call's).
    pub fn margs_at(&self, k: u32) -> &[TyId] {
        self.margs.iter().find(|(i, _)| *i == k).map(|(_, a)| &a[..]).unwrap_or(&[])
    }
    pub fn closure(&self, e: ExprId) -> Option<&ClosureTy> {
        self.closures.iter().find(|c| c.expr == e.index() as u32)
    }
    pub fn target(&self, e: ExprId) -> Option<ExprId> {
        self.targets.iter().find(|(i, _)| *i == e.index() as u32).map(|(_, t)| *t)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LoopKind {
    Loop,
    While,
    Block,
}

struct LoopCx {
    label: Option<Sym>,
    kind: LoopKind,
    expr: ExprId,
    ty: Option<TyId>,
    broken: bool,
}

pub struct Ck<'a> {
    pub s: &'a mut Sema,
    pub ast: &'a Ast,
    pub t: &'a mut Tables,
    pub inf: Infer,
    file: FileId,
    ret: TyId,
    self_ty: Option<TyId>,
    locals: Vec<(Sym, VarId)>,
    scope: ScopeId,
    prefix: String,
    loops: Vec<LoopCx>,
    neg_lits: Vec<ExprId>,
    /// `?`s whose operand's error type was unknown (G75: `parse()?`'s
    /// `<F as FromStr>::Err`): (span, the fn's error type, the operand's),
    /// related once selection decides it.
    try_errs: Vec<(Sp, TyId, TyId)>,
    /// Inside `unsafe` (a block, an `unsafe fn`'s body): E0133's.
    unsafe_depth: u32,
    /// G176: the left side of the `=` being checked (a union field
    /// written there needs no `unsafe`).
    assign_lhs: Option<ExprId>,
    /// The target of the `as` whose operand is being checked (G34).
    cast_to: Option<TyId>,
    lits: Vec<ExprId>,
    errors0: u32,
    /// Checking a call's arguments (reborrows there are two-phase).
    in_args: bool,
    /// The body's trait bounds, closed under supertraits, and its Copy
    /// bits.
    env: Vec<super::traits::Bound>,
    copy: u64,
    /// `ty: Trait<args>` to hold, checked once types are known (E0277).
    obligs: Vec<(Sp, TyId, u32, Vec<TyId>)>,
    /// The trait of the impl (or trait) the body's fn is in: in scope for
    /// its method calls, as rustc has it.
    own_trait: Option<u32>,
    func: FnId,
    /// Inside a closure's body (`break` there: E0267).
    in_closure: bool,
    /// G124: a call's lone closure argument's hint, the expected ADT's first
    /// argument (`Box<dyn Fn*(..)>`'s dyn: rustc deduces through the coercion)
    dyn_hint: Option<TyId>,
}

/// Whether `e` is a place expression (assignable, borrowable in place).
/// `..` or `name @ ..` in a slice pattern.
pub fn is_rest_pat(ast: &Ast, p: PatId) -> bool {
    match ast[p].kind {
        PatKind::Rest => true,
        PatKind::Ident { sub: Some(s), .. } => matches!(ast[s].kind, PatKind::Rest),
        _ => false,
    }
}

pub fn is_place(ast: &Ast, e: ExprId) -> bool {
    match ast[e].kind {
        ExprKind::Path(_) | ExprKind::Field(..) | ExprKind::Index(..) | ExprKind::Unary(AU::Deref, _) => true,
        ExprKind::Paren(x) => is_place(ast, x),
        _ => false,
    }
}

impl Sema {
    /// Pass 2 for one function: parse, check, build IR.
    pub fn check_fn(&mut self, f: FnId, ast: &mut Ast) {
        // G35: a fn returning `impl Tr` is checked once, maybe for a caller
        if let Some(o) = self.opaques.iter_mut().find(|o| o.0 == f) {
            if o.2 != 0 {
                return;
            }
            o.2 = 1;
        }
        let cur = self.cur_fn.replace(f);
        self.check_fn_in(f, ast);
        self.cur_fn = cur;
    }

    fn check_fn_in(&mut self, f: FnId, ast: &mut Ast) {
        let info = &self.fninfo[f.0 as usize];
        let (Some(sp), file) = (info.body, info.file) else { return };
        let ed = self.opts.edition;
        let d0 = self.diags.len();
        let e = crate::syntax::parse_body(&self.srcs[file.0 as usize], sp, file, ed, ast, &mut self.sy, &mut self.diags);
        // G77: its parameters' patterns, into the body's Ast
        let mut pats = Vec::new();
        for (_, i, psp) in self.param_pats.iter().filter(|x| x.0 == f).copied().collect::<Vec<_>>() {
            if let Some(p) = crate::syntax::parse_pat(&self.srcs[file.0 as usize], psp, file, ed, ast, &mut self.sy, &mut self.diags) {
                pats.push((i, p));
            }
        }
        // this body's parse errors (earlier bodies' errors don't stop it)
        if crate::syntax::has_errors(&self.diags[d0..]) {
            self.errors += 1;
            return;
        }
        self.probe(crate::sema::Phase::BodyParsed(f));
        // the tables and inference variables of the last body, reused
        let mut tables = core::mem::take(&mut self.tables_scratch);
        let errors0 = self.errors;
        {
            let mut ck = Ck::new(self, ast, &mut tables, f);
            ck.t.param_pats = pats;
            ck.check_body(f, e);
            let mut inf = core::mem::take(&mut ck.inf);
            inf.trim();
            ck.s.infer_scratch = inf;
        }
        self.probe(crate::sema::Phase::BodyChecked(f));
        if self.errors == errors0 {
            let body = crate::ir::build::build_fn(self, ast, &tables, f, e);
            if self.opaques.iter().any(|o| o.0 == f) {
                self.hidden_regions(f);
            }
            // (G215: the closures' obligations before the body goes in: a
            // `.clone()` of a closure that isn't Clone built a call to no
            // impl)
            if !self.closure_obligs.is_empty() {
                self.check_closure_obligs(f);
            }
            if self.errors == errors0 {
                self.push_body(body);
            }
            // (G199: or building its IR: its last expression)
            self.overflow_err(file, ast.exprs.last().map_or(sp, |x| x.sp));
        }
        self.closure_obligs.clear();
        tables.trim();
        self.tables_scratch = tables;
    }

    /// `t: tr<args>` doesn't hold: E0277.
    pub fn unmet_bound(&mut self, file: FileId, sp: Sp, t: TyId, tr: u32, args: &[TyId]) {
        if self.overflow_err(file, sp) {
            return;
        }
        let ts = self.ty_str(t);
        let m = if tr == self.display_trait {
            cat(&["`", &ts, "` doesn't implement `std::fmt::Display`"])
        } else if tr == self.debug_trait {
            cat(&["`", &ts, "` doesn't implement `Debug`"])
        } else {
            let mut n = String::from(self.trait_name(tr));
            if !args.is_empty() {
                n.push('<');
                for (i, &a) in args.iter().enumerate() {
                    if i > 0 {
                        n.push_str(", ");
                    }
                    n.push_str(&self.ty_str(a));
                }
                n.push('>');
            }
            cat(&["the trait bound `", &ts, ": ", &n, "` is not satisfied"])
        };
        self.error(file, sp, Some("E0277"), m);
    }

    /// The obligations about the closures of `f`'s body, once its IR (and
    /// so their kinds and captures) is built: a closure of kind K under a
    /// bound of kind B needs K <= B (E0525).
    fn check_closure_obligs(&mut self, f: FnId) {
        let bounds = self.fninfo[f.0 as usize].bounds.clone();
        let env = self.bound_closure(&bounds);
        let copy = self.tcx.func(f).copy_params;
        for (file, sp, t, tr, args) in core::mem::take(&mut self.closure_obligs) {
            if self.mentions_pending(t) || self.implements(t, tr, &args, &env, copy) {
                continue;
            }
            if let (TyKind::Closure(c, _), Some(b)) = (self.tcx.kind(t).clone(), self.fn_kind(tr)) {
                let k = self.tcx.closures[c.0 as usize].kind;
                if k as u8 > b as u8 {
                    let n = |k: crate::ty::ClosureKind| ["Fn", "FnMut", "FnOnce"][k as usize];
                    let m = cat(&["expected a closure that implements the `", n(b), "` trait, but this closure only implements `", n(k), "`"]);
                    self.error(file, sp, Some("E0525"), m);
                    continue;
                }
            }
            self.unmet_bound(file, sp, t, tr, &args);
        }
    }

    pub fn push_body(&mut self, mut body: crate::ir::Body) {
        if !self.lazy.is_empty() {
            self.need_refs(&mut body);
        }
        // (G199: not a body whose selections overflowed, E0275)
        #[cfg(debug_assertions)]
        if !self.sel_overflow {
            if let Err(m) = crate::ir::validate::validate(&self.tcx, &body) {
                let sym = self.tcx.func(body.func).symbol.clone();
                let text = crate::ir::print::print_body(&self.tcx, &self.sy, &body);
                panic!("rsc: invalid IR for {}: {}\n{}", sym, m, text);
            }
        }
        self.bodies.push(body);
    }
}

impl<'a> Ck<'a> {
    pub fn new(s: &'a mut Sema, ast: &'a Ast, t: &'a mut Tables, f: FnId) -> Ck<'a> {
        t.clear();
        let n = ast.exprs.len();
        t.ty.resize(n, TyId(0));
        t.res.resize(n, Res::None);
        t.adj.resize(n, Adjust::default());
        let np = ast.pats.len();
        t.pat_ty.resize(np, TyId(0));
        t.pat_derefs.resize(np, 0);
        t.pat_res.resize(np, PRes::None);
        let info = &s.fninfo[f.0 as usize];
        let (file, scope, self_ty) = (info.file, info.scope, info.self_ty);
        let ret = s.tcx.func(f).ret;
        let sym_name = s.tcx.func(f).symbol.clone();
        let prefix = cat(&[sym_name.strip_prefix("rs.").unwrap_or(&sym_name), "."]);
        let errors0 = s.errors;
        let mut inf = core::mem::take(&mut s.infer_scratch);
        inf.clear();
        let bounds = s.fninfo[f.0 as usize].bounds.clone();
        let env = s.bound_closure(&bounds);
        let copy = s.tcx.func(f).copy_params;
        let in_unsafe = s.unsafe_fns.contains(&f) as u32;
        // (f is the crate's: so is its impl)
        let own_trait = s.trait_decls.get(&f).map(|x| x.0).or_else(|| (s.impls.lib_len()..s.impls.len()).map(|i| &s.impls[i]).find(|im| im.methods.contains(&Some(f))).map(|im| im.tr));
        Ck {
            s,
            ast,
            t,
            inf,
            file,
            ret,
            self_ty,
            locals: Vec::new(),
            scope,
            prefix,
            loops: Vec::new(),
            neg_lits: Vec::new(),
            try_errs: Vec::new(),
            unsafe_depth: in_unsafe,
            assign_lhs: None,
            cast_to: None,
            lits: Vec::new(),
            errors0,
            in_args: false,
            env,
            copy,
            obligs: Vec::new(),
            own_trait,
            func: f,
            in_closure: false,
            dyn_hint: None,
        }
    }

    fn err(&mut self, sp: Sp, code: &'static str, msg: String) {
        self.s.error(self.file, sp, if code.is_empty() { None } else { Some(code) }, msg);
    }

    fn tys(&self, t: TyId) -> String {
        let t = self.inf.shallow(t);
        match self.inf.var_kind(t) {
            Some(VarKind::Int) => return String::from("{integer}"),
            Some(VarKind::Float) => return String::from("{float}"),
            Some(_) => return String::from("_"),
            None => {}
        }
        // resolve shallowly nested vars for printing
        let mut out = String::new();
        self.s.ty_str_into(t, &mut out);
        out
    }

    fn mismatch(&mut self, sp: Sp, exp: TyId, found: TyId) {
        let m = cat(&["mismatched types: expected `", &self.tys(exp), "`, found `", &self.tys(found), "`"]);
        self.err(sp, "E0308", m);
    }

    /// A fresh variable that unifies with anything: the type of an
    /// expression that had an error.
    fn err_ty(&mut self) -> TyId {
        self.inf.new_var(VarKind::Gen)
    }

    fn sh(&self, t: TyId) -> TyId {
        self.inf.shallow(t)
    }

    /// The kind of `t` after following variables, or None for a variable.
    fn kind_of(&self, t: TyId) -> Option<TyKind> {
        let t = self.sh(t);
        if is_var(t) {
            None
        } else {
            Some(self.s.tcx.kind(t).clone())
        }
    }

    fn unify(&mut self, a: TyId, b: TyId) -> bool {
        self.inf.unify(&self.s.tcx, a, b)
    }

    fn mk(&mut self, k: TyKind) -> TyId {
        self.s.tcx.intern(k)
    }

    // ------------------------------------------------------------ the body

    fn check_body(&mut self, f: FnId, body: ExprId) {
        let params = self.s.src_params(f).to_vec();
        let infos = self.s.fninfo[f.0 as usize].params.clone();
        for (i, p) in infos.iter().enumerate() {
            match p.name {
                Some(n) => {
                    let v = self.new_var(n, params[i], p.mutable, p.sp, None);
                    self.t.params.push(Some(v));
                    self.push_local(n, v);
                }
                None => self.t.params.push(None),
            }
        }
        // G35: `-> impl Tr` is the body's type, with Tr's bounds on it
        let op = match *self.s.tcx.kind(self.ret) {
            TyKind::Param(k @ super::traits::OPAQUE..super::traits::ALIAS) => Some((k - super::traits::OPAQUE) as usize),
            _ => None,
        };
        if let Some(k) = op {
            let v = self.inf.new_var(VarKind::Gen);
            let bs = self.s.opaques[k].1.clone();
            self.bound_obligs(self.ast[body].sp, Some(v), &bs, &[]);
            self.ret = v;
        }
        // G77: the patterns, bound as a closure's
        for (i, p) in self.t.param_pats.clone() {
            self.pat_top(p, params[i as usize], false);
        }
        let ret = self.ret;
        self.expr_coerce(body, ret);
        self.truncate_locals(0);
        self.finish();
        if let Some(k) = op {
            let h = self.inf.resolve(&mut self.s.tcx, ret, self.s.p.unit);
            self.s.set_hidden(f, k, h);
        }
    }

    fn new_var(&mut self, name: Sym, ty: TyId, mutable: bool, sp: Sp, by_ref: Option<Mutbl>) -> VarId {
        self.t.vars.push(VarInfo { name, ty, mutable, sp, by_ref, shadows: 0 });
        self.t.vars.len() as u32 - 1
    }

    /// Resolves every type in the tables.
    fn finish(&mut self) {
        let p = self.s.p;
        self.select_pending();
        // G75: a `?`'s error type selection left unknown is the fn's
        if !self.try_errs.is_empty() {
            for (sp, f, x) in core::mem::take(&mut self.try_errs) {
                self.try_err(sp, f, x);
            }
            self.select_pending();
        }
        self.inf.apply_defaults(p.i32_, p.f64_, p.unit);
        // what the fallback decided selects in turn, as rustc selects again
        // after it: `(0..3).len()`'s `Range<i32>: ExactSizeIterator` gives
        // the `Item` its impl was ambiguous on (G30)
        if !self.obligs.is_empty() {
            self.select_pending();
            self.inf.apply_defaults(p.i32_, p.f64_, p.unit);
        }
        let had_errors = self.s.errors != self.errors0;
        let fallback = p.unit;
        let mut unresolved: Option<Sp> = None;
        for i in 0..self.t.ty.len() {
            let t = self.t.ty[i];
            if !had_errors && unresolved.is_none() && self.inf.has_vars(&self.s.tcx, t) {
                unresolved = Some(self.ast.exprs[i].sp);
            }
            self.t.ty[i] = self.inf.resolve(&mut self.s.tcx, t, fallback);
        }
        for i in 0..self.t.pat_ty.len() {
            let t = self.t.pat_ty[i];
            self.t.pat_ty[i] = self.inf.resolve(&mut self.s.tcx, t, fallback);
        }
        for i in 0..self.t.vars.len() {
            let t = self.t.vars[i].ty;
            if !had_errors && unresolved.is_none() && self.inf.has_vars(&self.s.tcx, t) {
                unresolved = Some(self.t.vars[i].sp);
            }
            self.t.vars[i].ty = self.inf.resolve(&mut self.s.tcx, t, fallback);
        }
        for i in 0..self.t.closures.len() {
            let c = &mut self.t.closures[i];
            c.ret = self.inf.resolve(&mut self.s.tcx, c.ret, fallback);
            for j in 0..c.params.len() {
                c.params[j] = self.inf.resolve(&mut self.s.tcx, c.params[j], fallback);
            }
        }
        for i in 0..self.t.margs.len() {
            for j in 0..self.t.margs[i].1.len() {
                let t = self.t.margs[i].1[j];
                if !had_errors && unresolved.is_none() && self.inf.has_vars(&self.s.tcx, t) {
                    unresolved = Some(self.ast.exprs[(self.t.margs[i].0 & !(NEXT_KEY | DYN_KEY)) as usize].sp);
                }
                self.t.margs[i].1[j] = self.inf.resolve(&mut self.s.tcx, t, fallback);
            }
        }
        // (G49: an unmet bound on a known type, whose associated type was
        // left unknown, is rustc's E0277: `"2.5".parse::<f64>()` without
        // `FromStr for f64`)
        match unresolved {
            Some(sp) if !self.check_obligations(true) => self.err(sp, "E0282", String::from("type annotations needed")),
            None if !had_errors => {
                self.check_obligations(false);
            }
            _ => {}
        }
        // G181: a selection past select_depth's limit, here or above
        let sp = self.ast.exprs.last().map_or(Sp::default(), |x| x.sp);
        self.s.overflow_err(self.file, sp);
        // literal ranges (rustc's overflowing_literals, an error by default)
        let lits = core::mem::take(&mut self.lits);
        for e in lits {
            let t = self.t.ty[e.index()];
            if let TyKind::Int(it) = *self.s.tcx.kind(t) {
                let text = self.s.lit_text(self.file, self.ast[e].sp).to_vec();
                let v = lit::int_value(&text).unwrap_or(u128::MAX);
                let max = consts::int_range(it).1 as u128;
                let neg = self.neg_lits.contains(&e);
                if v > max + neg as u128 && !self.s.allow_lit_overflow {
                    let m = cat(&["literal out of range for `", int_name(it), "`"]);
                    self.err(self.ast[e].sp, "", m);
                }
            }
        }
    }

    // ------------------------------------------------------------ coercion

    /// Checks `e` against `target`, pushing the coercion into the tails of
    /// blocks, `if` and `match`, as rustc's CoerceMany does.
    pub fn expr_coerce(&mut self, e: ExprId, target: TyId) -> TyId {
        match self.ast[e].kind {
            ExprKind::Paren(x) => {
                let t = self.expr_coerce(x, target);
                self.t.ty[e.index()] = t;
                t
            }
            ExprKind::Block(b, None) if self.ast[b].kind == ast::BlockKind::Normal => {
                let t = self.block(b, Some(target), true);
                self.t.ty[e.index()] = t;
                t
            }
            ExprKind::If(..) | ExprKind::Match(..) | ExprKind::Loop(..) | ExprKind::Block(_, Some(_)) => {
                let t = self.expr_inner(e, Some(target), true);
                self.t.ty[e.index()] = t;
                t
            }
            _ => {
                let t = self.expr(e, Some(target));
                self.coerce(e, t, target);
                target
            }
        }
    }

    /// Coerces the value of `e` (type `actual`) to `target`.
    fn coerce(&mut self, e: ExprId, actual: TyId, target: TyId) -> bool {
        let a = self.sh(actual);
        let t = self.sh(target);
        if a == t {
            // a `&mut` place used where `&mut` is expected: reborrow it, as
            // rustc does, so that it isn't moved
            // (two-phase for call arguments, as rustc's AllowTwoPhase)
            if let Some(TyKind::Ref(Mutbl::Mut, _)) = self.kind_of(a) {
                if is_place(self.ast, e) {
                    let autoref = if self.in_args { 3 } else { 2 };
                    self.t.adj[e.index()] = Adjust { derefs: 1, autoref, ..Adjust::default() };
                    self.mark_mut(e);
                }
            }
            // a dyn pointer as the same (3.4.8): a `Cast(PtrToPtr)`, so that
            // borrowck may shorten its object lifetime, even behind `&mut`
            if let Some(TyKind::Ref(_, x) | TyKind::RawPtr(_, x)) = self.kind_of(a) {
                if matches!(self.kind_of(x), Some(TyKind::Dyn(..))) {
                    self.t.adj[e.index()].dyn_ = true;
                    self.t.margs.push((e.index() as u32 | DYN_KEY, alloc::vec![t]));
                }
            }
            return true;
        }
        if a == self.s.p.never {
            return true;
        }
        if self.dyn_coerce(e, a, t) {
            return true;
        }
        if let (Some(ka), Some(kt)) = (self.kind_of(a), self.kind_of(t)) {
            match (&ka, &kt) {
                (TyKind::Ref(ma, x), TyKind::Ref(mt, y)) if !(*ma == Mutbl::Not && *mt == Mutbl::Mut) => {
                    let (x, y, ma, mt) = (*x, *y, *ma, *mt);
                    // &[T; N] -> &[T]
                    if let (Some(TyKind::Array(ex, _)), Some(TyKind::Slice(ey))) = (self.kind_of(x), self.kind_of(y)) {
                        if self.unify(ex, ey) {
                            let mut adj = Adjust { unsize: true, ..Adjust::default() };
                            if ma != mt {
                                adj.derefs = 1;
                                adj.autoref = 1;
                            }
                            self.t.adj[e.index()] = adj;
                            return true;
                        }
                    }
                    // &mut T -> &T (a reborrow)
                    if ma == Mutbl::Mut && self.unify(x, y) {
                        let m = if mt == Mutbl::Not { 1 } else if self.in_args { 3 } else { 2 };
                        self.t.adj[e.index()] = Adjust { derefs: 1, autoref: m, ..Adjust::default() };
                        if m >= 2 {
                            self.mark_mut(e);
                        }
                        return true;
                    }
                    if ma == mt && self.unify(x, y) {
                        return true;
                    }
                    // &&T -> &T, &Box<T> -> &T, &Vec<T> -> &[T], &String -> &str
                    // (deref coercion)
                    let mut inner = x;
                    let mut n = 0u8;
                    while let Some(z) = self.deref_once(inner).filter(|_| n < 8) {
                        n += 1;
                        if self.unify(z, y) {
                            self.t.adj[e.index()] = Adjust { derefs: n + 1, autoref: if mt == Mutbl::Mut { 2 } else { 1 }, ..Adjust::default() };
                            if mt == Mutbl::Mut {
                                self.mark_mut(e);
                            }
                            return true;
                        }
                        inner = z;
                    }
                }
                // &mut T -> *mut T, &T -> *const T (a reborrow, then the
                // pointer), *mut T -> *const T
                (TyKind::Ref(ma, x) | TyKind::RawPtr(ma, x), TyKind::RawPtr(mt, y)) if (if matches!(ka, TyKind::Ref(..)) { *ma == Mutbl::Mut || *mt == Mutbl::Not } else { *ma == Mutbl::Mut && *mt == Mutbl::Not }) && self.unify(*x, *y) => {
                    let mt = *mt;
                    let mut adj = Adjust { ptr: true, ..Adjust::default() };
                    if matches!(ka, TyKind::Ref(..)) {
                        (adj.derefs, adj.autoref) = (1, 1 + (mt == Mutbl::Mut) as u8);
                        if mt == Mutbl::Mut {
                            self.mark_mut(e);
                        }
                    }
                    self.t.adj[e.index()] = adj;
                    return true;
                }
                // G80: a closure of this body (its captures are checked
                // with its IR: E0308 if it has any)
                (TyKind::Closure(c, xs), TyKind::FnPtr(..)) if self.t.closures.iter().any(|x| x.id == *c) => {
                    let (c, xs) = (*c, xs.clone());
                    if let Some((ps, r)) = self.closure_sig(c, &xs) {
                        let fp = self.mk(TyKind::FnPtr(ps, r));
                        if self.unify(fp, t) {
                            self.t.adj[e.index()] = Adjust { reify: true, ..Adjust::default() };
                            return true;
                        }
                    }
                }
                (TyKind::FnDef(f, args), TyKind::FnPtr(..)) => {
                    let (ps, r) = self.sig_of(*f, args);
                    let fp = self.mk(TyKind::FnPtr(ps, r));
                    if self.unify(fp, t) {
                        self.t.adj[e.index()] = Adjust { reify: true, ..Adjust::default() };
                        return true;
                    }
                }
                _ => {}
            }
        }
        if self.unify(a, t) {
            return true;
        }
        let sp = self.ast[e].sp;
        self.mismatch(sp, target, actual);
        false
    }

    /// `&T`, `&mut T`, `*T` or `Box<T>` to the same of a `dyn Tr` (3.4.4),
    /// T not a dyn: `T: Tr`, now or (T unknown yet) an obligation. Not
    /// when it surely fails (`&Box<dyn Tr>` derefs to `&dyn Tr` instead).
    fn dyn_coerce(&mut self, e: ExprId, a: TyId, t: TyId) -> bool {
        // (a `&mut` reborrowed, so that it isn't moved)
        let (x, y, mt, re) = match (self.kind_of(a), self.kind_of(t)) {
            (Some(k @ (TyKind::Ref(ma, x) | TyKind::RawPtr(ma, x))), Some(TyKind::Ref(mt, y) | TyKind::RawPtr(mt, y))) if ma == Mutbl::Mut || mt == Mutbl::Not => (x, y, mt, ma == Mutbl::Mut && matches!(k, TyKind::Ref(..))),
            (Some(TyKind::Adt(p, xs)), Some(TyKind::Adt(q, ys))) if p == q && Some(p) == self.s.tcx.lang.boxed && xs.len() == 1 && ys.len() == 1 => (xs[0], ys[0], Mutbl::Not, false),
            _ => return false,
        };
        let (Some(TyKind::Dyn(tr, args)), x) = (self.kind_of(y), self.sh(x)) else { return false };
        if matches!(self.kind_of(x), Some(TyKind::Dyn(..))) {
            if x != y {
                let sp = self.ast[e].sp;
                self.s.unsupported(self.file, sp, "this use of a `dyn`");
            }
            return x != y;
        }
        // (G122: its variables resolved first, `Wr<?T>` with ?T := i32:
        // Sema's walks read the type table, which holds no variables)
        let x = if self.inf.has_vars(&self.s.tcx, x) { x } else { self.inf.resolve(&mut self.s.tcx, x, x) };
        let known = !self.inf.has_vars(&self.s.tcx, x) && !self.s.mentions_pending(x);
        if !known || self.s.select(x, tr, &args, &self.env, self.copy).is_none() {
            // (E0277 then, unless a deref coercion may apply)
            if known && !matches!(self.kind_of(a), Some(TyKind::Adt(..))) && self.deref_once(x).is_some() {
                return false;
            }
            let sp = self.ast[e].sp;
            self.obligs.push((sp, x, tr, args));
        }
        let mut adj = Adjust { dyn_: true, ..Adjust::default() };
        if re {
            (adj.derefs, adj.autoref) = (1, if mt == Mutbl::Mut { 2 } else { 1 });
            if mt == Mutbl::Mut {
                self.mark_mut(e);
            }
        }
        self.t.adj[e.index()] = adj;
        self.t.margs.push((e.index() as u32 | DYN_KEY, alloc::vec![t]));
        true
    }

    // ------------------------------------------------------------ expressions

    pub fn expr(&mut self, e: ExprId, exp: Option<TyId>) -> TyId {
        let t = self.expr_inner(e, exp, false);
        self.t.ty[e.index()] = t;
        t
    }

    fn expr_inner(&mut self, e: ExprId, exp: Option<TyId>, coerce_arms: bool) -> TyId {
        crate::sys::stack_check();
        let ex = self.ast[e];
        let sp = ex.sp;
        let p = self.s.p;
        match ex.kind {
            ExprKind::Lit(l) => self.lit(e, l, exp),
            ExprKind::Paren(x) => self.expr(x, exp),
            ExprKind::Path(path) => self.path_expr(e, path),
            ExprKind::Unary(op, x) => self.unary(e, op, x, exp),
            ExprKind::Ref(m, x) => {
                let inner = exp.and_then(|t| match self.kind_of(t) {
                    Some(TyKind::Ref(_, i)) => Some(i),
                    _ => None,
                });
                // `&[1, 2]` against `&[T]`: the array's elements are coerced
                // to T (G89: `&[&[1, 1], &[1]]` against `&[&[i64]]`, as
                // rustc's check_expr_array); the array unsizes after
                let t = self.expr(x, inner);
                if m == ast::Mutability::Mut {
                    self.mark_mut(x);
                }
                self.mk(TyKind::Ref(mutbl(m), t))
            }
            ExprKind::Binary(op, a, b) => self.binary(e, op, a, b, exp),
            ExprKind::Assign(lhs, rhs) => {
                if let ExprKind::Path(pth) = self.ast[lhs].kind {
                    let segs = self.ast.list(self.ast[pth].segs);
                    if segs.len() == 1 && segs[0].name == sym::UNDERSCORE {
                        self.expr(rhs, None);
                        self.t.ty[lhs.index()] = p.unit;
                        return p.unit;
                    }
                }
                if !is_place(self.ast, lhs) {
                    self.err(self.ast[lhs].sp, "E0070", String::from("invalid left-hand side of assignment"));
                }
                self.assign_lhs = Some(lhs);
                let lt = self.expr(lhs, None);
                self.mark_mut(lhs);
                self.expr_coerce(rhs, lt);
                p.unit
            }
            ExprKind::AssignOp(op, lhs, rhs) => {
                if !is_place(self.ast, lhs) {
                    self.err(self.ast[lhs].sp, "E0067", String::from("invalid left-hand side of assignment"));
                }
                let lt = self.expr(lhs, None);
                self.mark_mut(lhs);
                let w = super::bin_which(op, true);
                if w.is_some() && self.overloadable(lt) {
                    // `a += b`: `AddAssign<B>::add_assign(&mut a, b)`
                    let w = w.unwrap_or_default();
                    if let Err(rt) = self.op_rhs(rhs, w, lt) {
                        if self.op_args(lt, w, &[rt]).is_none() {
                            self.op_err(sp, op, lt, rt);
                        }
                    }
                } else if matches!(op, AB::Shl | AB::Shr) {
                    let rt = self.expr(rhs, None);
                    let rt = self.deref_scalar(rhs, rt);
                    self.need_int(lhs, lt);
                    self.need_int(rhs, rt);
                } else {
                    // `n += x` with x: &i32 (core's `AddAssign<&i32> for i32`)
                    let rt = self.expr(rhs, Some(lt));
                    let rt = self.deref_scalar(rhs, rt);
                    if !self.unify(lt, rt) {
                        self.op_err(sp, op, lt, rt);
                    } else {
                        self.arith_ok(sp, op, lt);
                    }
                }
                p.unit
            }
            ExprKind::Cast(x, ty) => self.cast(e, x, ty),
            ExprKind::Call(f, args) => self.call(e, f, args, exp),
            ExprKind::MethodCall(mc) => self.method_call(e, mc),
            ExprKind::Field(base, m) => self.field(e, base, m),
            ExprKind::Index(base, idx) => self.index(e, base, idx),
            ExprKind::Try(x) => self.try_expr(e, x),
            ExprKind::Block(b, label) => {
                let kind = self.ast[b].kind;
                if kind == ast::BlockKind::Async || kind == ast::BlockKind::Const {
                    // (an inline const isn't evaluated: as a block, `const {
                    // &String::new() }` would be no 'static borrow)
                    self.s.unsupported(self.file, sp, if kind == ast::BlockKind::Async { "an `async` block" } else { "an inline `const` block" });
                    return self.err_ty();
                }
                if label.is_some() {
                    // rustc's coercion_target_type: the expected type only
                    // when the context requires it (ExpectHasType); a hint,
                    // as an `as` operand's ExpectCastableToType, gives a
                    // fresh variable, and the tail is checked with the hint
                    // and then coerced to it
                    let target = if coerce_arms { exp } else { None };
                    let ty = target.unwrap_or_else(|| self.inf.new_var(VarKind::Gen));
                    self.loops.push(LoopCx { label, kind: LoopKind::Block, expr: e, ty: Some(ty), broken: false });
                    let t = if target.is_some() || exp.is_none() {
                        self.block(b, Some(ty), true)
                    } else {
                        let t = self.block(b, exp, false);
                        match self.ast[b].tail {
                            Some(x) if t != p.never => {
                                self.coerce(x, t, ty);
                            }
                            None if t != p.never => {
                                if !self.unify(ty, p.unit) {
                                    let bs = self.ast[b].sp;
                                    let sp = Sp { lo: bs.hi.saturating_sub(1), hi: bs.hi };
                                    let m = cat(&["mismatched types: expected `", &self.tys(ty), "`, found `()`"]);
                                    self.err(sp, "E0308", m);
                                }
                            }
                            _ => {}
                        }
                        t
                    };
                    let cx = self.loops.pop().unwrap();
                    if t == p.never && !cx.broken {
                        return p.never;
                    }
                    return ty;
                }
                self.block(b, exp, false)
            }
            // (G225: not an `as` target's hint, rustc's adjust_for_branches:
            // `(if c { 512 } else { w }) as usize` with `w: i32`)
            ExprKind::If(..) => {
                let exp = exp.filter(|&t| coerce_arms || Some(t) != self.cast_to);
                self.if_chain(e, exp, coerce_arms)
            }
            ExprKind::Let(..) => {
                self.err(sp, "", String::from("expected expression, found `let` statement"));
                self.err_ty()
            }
            ExprKind::Match(scrut, arms) => {
                let exp = exp.filter(|&t| coerce_arms || Some(t) != self.cast_to);
                self.match_expr(e, scrut, arms, exp, coerce_arms)
            }
            ExprKind::While(c, body, label) => {
                let mark = self.locals.len();
                self.cond(c);
                self.loops.push(LoopCx { label, kind: LoopKind::While, expr: e, ty: None, broken: false });
                self.block(body, Some(p.unit), true);
                self.loops.pop();
                self.truncate_locals(mark);
                p.unit
            }
            ExprKind::Loop(body, label) => {
                self.loops.push(LoopCx { label, kind: LoopKind::Loop, expr: e, ty: if coerce_arms { exp } else { None }, broken: false });
                self.block(body, Some(p.unit), true);
                let cx = self.loops.pop().unwrap();
                if !cx.broken {
                    return p.never;
                }
                cx.ty.unwrap_or(p.unit)
            }
            ExprKind::For(pat, iter, body, label) => {
                let el = match self.ast[iter].kind {
                    ExprKind::Range(Some(a), Some(b), _) => {
                        let ta = self.expr(a, None);
                        let tb = self.expr(b, Some(ta));
                        if !self.unify(ta, tb) {
                            self.mismatch(self.ast[b].sp, ta, tb);
                        }
                        let t = self.sh(ta);
                        if !(self.inf.var_kind(t) == Some(VarKind::Int) || matches!(self.kind_of(t), Some(TyKind::Int(_)) | Some(TyKind::Char))) {
                            let m = cat(&["`", &self.tys(t), "` is not an iterator"]);
                            self.err(self.ast[iter].sp, "E0277", m);
                        }
                        self.t.ty[iter.index()] = p.unit;
                        ta
                    }
                    _ => self.for_iter(e, iter),
                };
                let mark = self.locals.len();
                self.pat_top(pat, el, false);
                self.loops.push(LoopCx { label, kind: LoopKind::While, expr: e, ty: None, broken: false });
                self.block(body, Some(p.unit), true);
                self.loops.pop();
                self.truncate_locals(mark);
                p.unit
            }
            ExprKind::Break(label, val) => {
                let Some(i) = self.find_loop(e, label, sp, true) else {
                    if let Some(v) = val {
                        self.expr(v, None);
                    }
                    return p.never;
                };
                self.loops[i].broken = true;
                let kind = self.loops[i].kind;
                match val {
                    Some(v) => {
                        if kind == LoopKind::While {
                            self.err(sp, "E0571", String::from("`break` with value from a `while` or `for` loop"));
                            self.expr(v, None);
                        } else {
                            let ty = match self.loops[i].ty {
                                Some(t) => t,
                                None => {
                                    let t = self.inf.new_var(VarKind::Gen);
                                    self.loops[i].ty = Some(t);
                                    t
                                }
                            };
                            self.expr_coerce(v, ty);
                        }
                    }
                    None => {
                        if kind != LoopKind::While {
                            let ty = *self.loops[i].ty.get_or_insert(p.unit);
                            if !self.unify(ty, p.unit) {
                                self.mismatch(sp, ty, p.unit);
                            }
                        }
                    }
                }
                p.never
            }
            ExprKind::Continue(label) => {
                if let Some(i) = self.find_loop(e, label, sp, false) {
                    if self.loops[i].kind == LoopKind::Block {
                        self.err(sp, "E0696", String::from("`continue` pointing to a labeled block"));
                    }
                }
                p.never
            }
            ExprKind::Return(val) => {
                let ret = self.ret;
                match val {
                    Some(v) => {
                        self.expr_coerce(v, ret);
                    }
                    None => {
                        if !self.unify(ret, p.unit) {
                            self.err(sp, "E0069", String::from("`return;` in a function whose return type is not `()`"));
                        }
                    }
                }
                p.never
            }
            ExprKind::Tuple(l) => {
                let xs: Vec<ExprId> = self.ast.list(l).to_vec();
                let exps: Vec<TyId> = match exp.and_then(|t| self.kind_of(t)) {
                    Some(TyKind::Tuple(ts)) if ts.len() == xs.len() => ts,
                    _ => Vec::new(),
                };
                let mut ts = Vec::new();
                for (i, &x) in xs.iter().enumerate() {
                    let t = match exps.get(i) {
                        Some(&et) => self.expr_coerce(x, et),
                        None => self.expr(x, None),
                    };
                    ts.push(t);
                }
                self.mk(TyKind::Tuple(ts))
            }
            ExprKind::Array(l) => {
                let xs: Vec<ExprId> = self.ast.list(l).to_vec();
                let (el, known) = match exp.and_then(|t| self.kind_of(t)) {
                    Some(TyKind::Array(t, _)) | Some(TyKind::Slice(t)) => (t, true),
                    _ => (self.inf.new_var(VarKind::Gen), false),
                };
                let el = self.elems(&xs, el, known);
                self.mk(TyKind::Array(el, xs.len() as u32))
            }
            ExprKind::Repeat(x, n) => {
                let el = match exp.and_then(|t| self.kind_of(t)) {
                    Some(TyKind::Array(t, _)) => t,
                    _ => self.inf.new_var(VarKind::Gen),
                };
                self.expr_coerce(x, el);
                let usz = p.usize_;
                // (G153: `[x; N]`, N an impl's const parameter: its marker)
                let len = match self.s.const_param(self.ast, n, self.scope) {
                    Some(i) => crate::ty::LENP + i,
                    None => match self.s.eval_in(self.ast, n, self.scope, self.self_ty, self.file, usz) {
                        Some(CVal::Int(v)) => v as u32,
                        _ => 0,
                    },
                };
                self.t.ty[n.index()] = usz;
                self.mk(TyKind::Array(el, len))
            }
            ExprKind::Struct(path, fields, base) => self.struct_lit(e, path, fields, base),
            ExprKind::Macro(m) => self.macro_expr(e, m, exp),
            // `a..b` as a value: std's `Range { start, end }` (3.2.3)
            ExprKind::Range(Some(a), Some(b), ast::RangeLimits::HalfOpen) if self.s.iter_lang[4].is_some() => {
                let r = crate::ty::AdtId(self.s.iter_lang[4].unwrap_or(0));
                self.range_value(a, b, exp, r)
            }
            // `a..=b`: std's `RangeInclusive::new(a, b)` (3.7, the builder's)
            ExprKind::Range(Some(a), Some(b), ast::RangeLimits::Closed) if matches!(self.s.std_item(b"iter", b"RangeInclusive", Ns::Type), Some(Def::Adt(_))) => {
                let Some(Def::Adt(r)) = self.s.std_item(b"iter", b"RangeInclusive", Ns::Type) else { return self.err_ty() };
                self.range_value(a, b, exp, r)
            }
            // `a..`, `..b`, `..` (G63), `..=b` (G63b): std's RangeFrom,
            // RangeTo, RangeFull, RangeToInclusive
            ExprKind::Range(a, b, lim) => {
                let n: &[u8] = match (a, b, lim) {
                    (Some(_), None, _) => b"RangeFrom",
                    (None, Some(_), ast::RangeLimits::HalfOpen) => b"RangeTo",
                    (None, Some(_), _) => b"RangeToInclusive",
                    (None, None, _) => b"RangeFull",
                    _ => b"",
                };
                let Some(Def::Adt(r)) = self.s.std_item(b"iter", n, Ns::Type).filter(|_| !n.is_empty()) else {
                    self.s.unsupported(self.file, sp, "this range outside `for` and slicing");
                    return self.err_ty();
                };
                let hint = match exp.and_then(|t| self.kind_of(t)) {
                    Some(TyKind::Adt(x, xs)) if x == r => xs.first().copied(),
                    _ => None,
                };
                let args = a.or(b).map(|x| self.expr(x, hint)).into_iter().collect();
                self.mk(TyKind::Adt(r, args))
            }
            ExprKind::Closure(c) => self.closure(e, c, exp),
            ExprKind::Await(_) => {
                self.s.unsupported(self.file, sp, "`.await`");
                self.err_ty()
            }
            ExprKind::RawRef(..) => {
                self.s.unsupported(self.file, sp, "`&raw`");
                self.err_ty()
            }
            ExprKind::Err => self.err_ty(),
        }
    }

    /// Array or `vec!` elements coerced to `el`. Without an expected
    /// element type, two different fn items or closures meet at a fn
    /// pointer (G80: rustc's CoerceMany LUB), the earlier ones reified.
    fn elems(&mut self, xs: &[ExprId], mut el: TyId, known: bool) -> TyId {
        for (i, &x) in xs.iter().enumerate() {
            if known || i == 0 {
                self.expr_coerce(x, el);
                continue;
            }
            let tx = self.expr(x, Some(el));
            match self.fn_lub(el, tx) {
                Some(fp) => {
                    for &y in &xs[..=i] {
                        let ty = self.t.ty[y.index()];
                        self.coerce(y, ty, fp);
                    }
                    el = fp;
                }
                None => {
                    self.coerce(x, tx, el);
                }
            }
        }
        el
    }

    /// The fn pointer two different callables meet at: fn items, closures
    /// of this body, or one a fn pointer; None if they don't.
    fn fn_lub(&mut self, a: TyId, b: TyId) -> Option<TyId> {
        let (a, b) = (self.sh(a), self.sh(b));
        let item = |k: Option<TyKind>| matches!(k, Some(TyKind::FnDef(..) | TyKind::Closure(..)));
        // (a reference to one: no; the caller's coercion says E0308)
        if a == b || !(item(self.kind_of(a)) || item(self.kind_of(b))) {
            return None;
        }
        let (ps, r) = self.fn_sig_of(a)?;
        let (qs, s) = self.fn_sig_of(b)?;
        let fp = self.mk(TyKind::FnPtr(ps, r));
        let fq = self.mk(TyKind::FnPtr(qs, s));
        self.unify(fp, fq).then_some(fp)
    }

    /// The result type of two branches: either may diverge.
    /// An `if` and its `else if` chain (G179): one level of the chain at a
    /// time in a loop, the joins after, innermost first (a recursion per
    /// `else if` was ~450 B of board stack each).
    fn if_chain(&mut self, mut e: ExprId, mut exp: Option<TyId>, mut coerce_arms: bool) -> TyId {
        let p = self.s.p;
        let mut pend: Vec<(ExprId, Option<ExprId>, TyId, Option<TyId>)> = Vec::new();
        let mut t = loop {
            let ExprKind::If(c, then, els) = self.ast[e].kind else { break self.err_ty() };
            let sp = self.ast[e].sp;
            let mark = self.locals.len();
            self.cond(c);
            let target = if coerce_arms { exp } else { None };
            let tt = self.block(then, if els.is_some() { exp } else { Some(p.unit) }, target.is_some() || els.is_none());
            self.truncate_locals(mark);
            match els {
                None => {
                    if tt != p.never && self.sh(tt) != p.unit && !self.unify(tt, p.unit) {
                        let m = cat(&["`if` may be missing an `else` clause: expected `()`, found `", &self.tys(tt), "`"]);
                        self.err(sp, "E0317", m);
                    }
                    // its `()` is the coercion target's (a closure's
                    // return, G27: `|x| { if x > 0 {} }`)
                    // (E0308 when it already isn't: `'b: { if c { break 'b
                    // 1u8; } }`)
                    if let Some(t) = target {
                        if !self.unify(t, p.unit) {
                            self.mismatch(sp, t, p.unit);
                        }
                    }
                    break p.unit;
                }
                Some(x) => {
                    let tail = self.ast[then].tail;
                    if let ExprKind::If(..) = self.ast[x].kind {
                        // as expr_coerce(x, t) or expr(x, ..) would
                        pend.push((x, tail, tt, target));
                        (exp, coerce_arms) = match target {
                            Some(t) => (Some(t), true),
                            None => (exp.or(Some(tt)), false),
                        };
                        e = x;
                        continue;
                    }
                    let et = match target {
                        Some(t) => self.expr_coerce(x, t),
                        None => self.expr(x, exp.or(Some(tt))),
                    };
                    break self.join(x, tail, tt, et, target);
                }
            }
        };
        while let Some((x, tail, tt, target)) = pend.pop() {
            self.t.ty[x.index()] = t;
            t = self.join(x, tail, tt, t, target);
        }
        t
    }

    fn join(&mut self, b: ExprId, a: Option<ExprId>, ta: TyId, tb: TyId, target: Option<TyId>) -> TyId {
        let p = self.s.p;
        if let Some(t) = target {
            if ta == p.never && tb == p.never {
                return p.never;
            }
            return t;
        }
        if ta == p.never {
            return tb;
        }
        if tb == p.never {
            return ta;
        }
        // G80: two fn items or closures, at a fn pointer
        if let (Some(a), Some(fp)) = (a, self.fn_lub(ta, tb)) {
            self.coerce(a, ta, fp);
            self.coerce(b, tb, fp);
            return fp;
        }
        if !self.unify(ta, tb) {
            let m = cat(&["`if` and `else` have incompatible types: expected `", &self.tys(ta), "`, found `", &self.tys(tb), "`"]);
            // at the else expression (a block: its `{`); rustc points at the
            // block's tail expression. Same code, and spans aren't gated.
            self.err(self.ast[b].sp, "E0308", m);
        }
        ta
    }

    fn find_loop(&mut self, e: ExprId, label: Option<Sym>, sp: Sp, is_break: bool) -> Option<usize> {
        let found = match label {
            Some(l) => self.loops.iter().rposition(|c| c.label == Some(l)),
            None => self.loops.iter().rposition(|c| c.kind != LoopKind::Block),
        };
        match found {
            Some(i) => {
                self.t.targets.push((e.index() as u32, self.loops[i].expr));
                Some(i)
            }
            None => {
                match label {
                    Some(l) => {
                        let m = cat(&["use of undeclared label `", self.s.name(l), "`"]);
                        self.err(sp, "E0426", m);
                    }
                    None => {
                        let m = if is_break { "`break` outside of a loop" } else { "`continue` outside of a loop" };
                        self.err(sp, if self.in_closure { "E0267" } else { "E0268" }, String::from(m));
                    }
                }
                None
            }
        }
    }

    fn lit(&mut self, e: ExprId, l: ast::Lit, exp: Option<TyId>) -> TyId {
        let p = self.s.p;
        match l.kind {
            LitKind::Int if l.suffix == Suffix::F32 => p.f32_,
            LitKind::Int if l.suffix == Suffix::F64 => p.f64_,
            LitKind::Int => {
                self.lits.push(e);
                if let Some(it) = consts::suffix_int(l.suffix) {
                    return self.s.int_of(it);
                }
                if matches!(l.suffix, Suffix::U128 | Suffix::I128) {
                    self.s.unsupported(self.file, self.ast[e].sp, "a 128-bit integer");
                    return p.i32_;
                }
                if let Some(t) = exp {
                    let t = self.sh(t);
                    if self.inf.var_kind(t) == Some(VarKind::Int) || matches!(self.kind_of(t), Some(TyKind::Int(_))) {
                        return t;
                    }
                }
                self.inf.new_var(VarKind::Int)
            }
            LitKind::Float => match l.suffix {
                Suffix::F32 => p.f32_,
                Suffix::F64 => p.f64_,
                _ => {
                    if let Some(t) = exp {
                        let t = self.sh(t);
                        if self.inf.var_kind(t) == Some(VarKind::Float) || matches!(self.kind_of(t), Some(TyKind::Float(_))) {
                            return t;
                        }
                    }
                    self.inf.new_var(VarKind::Float)
                }
            },
            LitKind::Bool(_) => p.bool_,
            LitKind::Char => p.char_,
            LitKind::Byte => p.u8_,
            LitKind::Str => p.str_ref,
            LitKind::ByteStr => {
                let text = self.s.lit_text(self.file, self.ast[e].sp).to_vec();
                let mut out = Vec::new();
                lit::str_value(&text, &mut out);
                let arr = self.mk(TyKind::Array(p.u8_, out.len() as u32));
                self.mk(TyKind::Ref(Mutbl::Not, arr))
            }
            LitKind::CStr => {
                self.s.unsupported(self.file, self.ast[e].sp, "a C string literal");
                self.err_ty()
            }
        }
    }

    /// O(1), each name's locals chained (`Sema::local_head`, a var's
    /// `shadows`), not a scan of the locals in scope (F's scaling report:
    /// quadratic in a fn's size).
    fn lookup_local(&self, name: Sym) -> Option<VarId> {
        self.s.local_head.get(name.index() as u32)?.checked_sub(1)
    }

    #[inline(never)]
    fn push_local(&mut self, n: Sym, v: VarId) {
        let i = n.index() as u32;
        self.t.vars[v as usize].shadows = self.s.local_head.get(i).unwrap_or(0);
        self.s.local_head.insert(i, v + 1);
        self.locals.push((n, v));
    }

    #[inline(never)]
    fn truncate_locals(&mut self, mark: usize) {
        while self.locals.len() > mark {
            let (n, v) = self.locals.pop().unwrap();
            self.s.local_head.insert(n.index() as u32, self.t.vars[v as usize].shadows);
        }
    }

    /// The type of `Adt(a, fresh vars)`.
    /// adt_fresh for a value being built: its parameters' bounds (G22)
    /// become obligations (a hole, a bound's associated type: a variable).
    fn adt_new(&mut self, sp: Sp, a: AdtId) -> (TyId, Vec<TyId>) {
        let (t, args) = self.adt_fresh(a);
        if let Some(k) = self.s.adt_bounds.iter().position(|x| x.0 == a) {
            let bs = self.s.adt_bounds[k].1.clone();
            self.bound_obligs(sp, None, &bs, &args);
        }
        let cp = self.s.adtinfo[a.0 as usize].copy_params;
        for (k, &x) in args.iter().enumerate() {
            if k < 64 && cp & (1u64 << k) != 0 {
                self.obligs.push((sp, x, super::traits::COPY, Vec::new()));
            }
        }
        (t, args)
    }

    /// Bounds `bs` at `args` as obligations (on `on` instead of each
    /// bound's type, if given); an associated type a bound leaves open
    /// (a hole) is a fresh variable.
    fn bound_obligs(&mut self, sp: Sp, on: Option<TyId>, bs: &[super::traits::Bound], args: &[TyId]) {
        for b in bs {
            let bt = on.unwrap_or_else(|| self.s.tcx.subst(b.ty, args));
            let ba = b.args.iter().map(|&x| if matches!(self.s.tcx.kind(x), TyKind::Param(super::traits::HOLE..)) { self.inf.new_var(VarKind::Gen) } else { self.s.tcx.subst(x, args) }).collect();
            self.obligs.push((sp, bt, b.tr, ba));
        }
    }

    /// `Adt(a, args)`, the written `args` followed by fresh variables for
    /// its hidden parameters (G6; its bounds decide them).
    fn adt_ty(&mut self, a: AdtId, mut args: Vec<TyId>) -> TyId {
        while args.len() < self.s.tcx.adts[a.0 as usize].generics as usize {
            args.push(self.inf.new_var(VarKind::Gen));
        }
        self.mk(TyKind::Adt(a, args))
    }

    fn adt_fresh(&mut self, a: AdtId) -> (TyId, Vec<TyId>) {
        let n = self.s.tcx.adts[a.0 as usize].generics;
        let args: Vec<TyId> = (0..n).map(|_| self.inf.new_var(VarKind::Gen)).collect();
        let t = self.mk(TyKind::Adt(a, args.clone()));
        (t, args)
    }

    fn path_expr(&mut self, e: ExprId, path: ast::PathId) -> TyId {
        let pa = self.ast[path];
        let segs = self.ast.list(pa.segs);
        if segs.len() == 1 && pa.qself.is_none() && !pa.global {
            let name = segs[0].name;
            if let Some(v) = self.lookup_local(name) {
                self.t.res[e.index()] = Res::Local(v);
                return self.t.vars[v as usize].ty;
            }
            if name == sym::UNDERSCORE {
                self.err(self.ast[e].sp, "", String::from("in expressions, `_` can only be used on the left-hand side of an assignment"));
                return self.err_ty();
            }
        }
        let d = match self.s.resolve_path(self.ast, path, self.scope, Ns::Value, self.self_ty, self.file, false) {
            Some(d) => d,
            None => {
                if let Some(t) = self.type_relative(e, path) {
                    return t;
                }
                // again, for the error
                self.s.resolve_path(self.ast, path, self.scope, Ns::Value, self.self_ty, self.file, true);
                return self.err_ty();
            }
        };
        let mut ty = self.def_value(e, d);
        if let Def::Fn(f) = d {
            if self.s.trait_decls.get(&f).is_some_and(|x| x.0 == self.s.drop_trait) {
                self.err(self.ast[e].sp, "E0040", String::from("explicit use of destructor method"));
            }
            if self.s.tcx.func(f).generics > 0 {
                let args = self.fn_type_args(path, f);
                self.push_obligations(self.ast[e].sp, f, &args);
                ty = self.mk(TyKind::FnDef(f, args));
            }
        }
        // `None::<i32>`, `Option::<i32>::None`: the enum's type arguments
        if let Def::Variant(a, _) = d {
            let n = self.s.adtinfo[a.0 as usize].params as usize;
            if let Some(args) = self.path_type_args(path, n) {
                let want = self.adt_ty(a, args);
                let got = match self.kind_of(ty) {
                    Some(TyKind::FnPtr(_, r)) => r,
                    _ => ty,
                };
                if !self.unify(got, want) {
                    self.mismatch(self.ast[e].sp, want, got);
                }
            }
        }
        ty
    }

    /// The type arguments written on the last segment of `path` (or the one
    /// before it, `Option::<T>::None`), checked against `n` parameters.
    fn path_type_args(&mut self, path: ast::PathId, n: usize) -> Option<Vec<TyId>> {
        let segs = self.ast.list(self.ast[path].segs);
        let k = segs.len();
        let ga = segs.get(k.wrapping_sub(1)).and_then(|s| s.args).or_else(|| if k >= 2 { segs[k - 2].args } else { None })?;
        let ast::GenericArgs::Angle(l) = self.ast[ga] else { return None };
        let mut tys = Vec::new();
        for g in self.ast.list(l).to_vec() {
            if let ast::GenericArg::Type(x) = g {
                tys.push(x);
            }
        }
        if tys.len() != n {
            let m = cat(&["wrong number of generic arguments: expected ", &crate::sema::num(n as u64), ", found ", &crate::sema::num(tys.len() as u64)]);
            let sp = segs.last().map(|s| s.sp).unwrap_or_default();
            self.err(sp, "E0107", m);
            return None;
        }
        let mut out = Vec::new();
        for x in tys {
            out.push(self.s.resolve_ty(self.ast, x, self.scope, self.self_ty, self.file, Some(&mut self.inf)));
        }
        Some(out)
    }

    /// The parameter and return types of `f` at type arguments `args`.
    fn sig_of(&mut self, f: FnId, args: &[TyId]) -> (Vec<TyId>, TyId) {
        self.s.sig_of(f, args)
    }

    /// Fresh variables for the type parameters of `f`: the impl's first,
    /// then its own, with those the path writes (`f::<T>`, `Pair::<T>::f`,
    /// `Self::f`) unified in.
    fn fn_type_args(&mut self, path: ast::PathId, f: FnId) -> Vec<TyId> {
        let g = self.s.tcx.func(f).generics;
        let pg = self.s.fninfo[f.0 as usize].parent_generics;
        let vars: Vec<TyId> = (0..g).map(|_| self.inf.new_var(VarKind::Gen)).collect();
        let segs: Vec<ast::PathSeg> = self.ast.list(self.ast[path].segs).to_vec();
        let k = segs.len();
        // (not the parameters its bounds' associated types added)
        let hidden = self.s.hidden.iter().find(|x| x.0 == f).map_or(0, |x| x.1);
        if let Some(ga) = segs[k - 1].args {
            if let Some(own) = self.angle_types(ga, (g - pg - hidden) as usize, segs[k - 1].sp) {
                for (i, t) in own.into_iter().enumerate() {
                    self.unify(vars[pg as usize + i], t);
                }
            }
        }
        if pg > 0 && k >= 2 {
            let impl_self = self.s.fninfo[f.0 as usize].self_ty;
            // G256: `Alias::f` (`type AtomicU8 = Atomic<u8>`): the alias's type
            let alias = match self.s.mod_scope(self.scope, &segs[..k - 2]).and_then(|sc| if k == 2 { self.s.lookup(sc, segs[0].name, Ns::Type) } else { self.s.lookup_in(sc, segs[k - 2].name, Ns::Type) }) {
                Some(Def::TyAlias(t)) => self.alias_at(t, segs[k - 2]),
                _ => None,
            };
            let written = if segs[k - 2].name == sym::SELF_UPPER {
                self.self_ty
            } else if alias.is_some() {
                alias
            } else {
                match (segs[k - 2].args, impl_self.map(|t| self.s.tcx.kind(t).clone())) {
                    (Some(ga), Some(TyKind::Adt(a, _))) => {
                        let n = self.s.adtinfo[a.0 as usize].params as usize;
                        self.angle_types(ga, n, segs[k - 2].sp).map(|args| self.adt_ty(a, args))
                    }
                    // G119: a trait's own (`Get::<u8>::get(&w)`), after Self
                    (Some(ga), _) => {
                        if let Some(&(tr, _)) = self.s.trait_decls.get(&f) {
                            let n = self.s.traits[tr as usize].declared as usize;
                            for (i, t) in self.angle_types_upto(ga, n, segs[k - 2].sp).unwrap_or_default().into_iter().enumerate() {
                                self.unify(vars[1 + i], t);
                            }
                        }
                        None
                    }
                    _ => None,
                }
            };
            if let (Some(w), Some(is)) = (written, impl_self) {
                let is = self.s.tcx.subst(is, &vars);
                if !self.unify(is, w) {
                    let sp = self.ast.path_sp(path);
                    self.mismatch(sp, w, is);
                }
            }
        }
        vars
    }

    /// The types of `<..>` (lifetimes skipped), checked against `n`.
    fn angle_types(&mut self, ga: ast::GenericArgsId, n: usize, sp: Sp) -> Option<Vec<TyId>> {
        self.angle_types_n(ga, n, sp, true)
    }

    /// As `angle_types`, at most `n` (a trait's, its defaults left out).
    fn angle_types_upto(&mut self, ga: ast::GenericArgsId, n: usize, sp: Sp) -> Option<Vec<TyId>> {
        self.angle_types_n(ga, n, sp, false)
    }

    fn angle_types_n(&mut self, ga: ast::GenericArgsId, n: usize, sp: Sp, exact: bool) -> Option<Vec<TyId>> {
        let ast::GenericArgs::Angle(l) = self.ast[ga] else {
            self.s.unsupported(self.file, sp, "parenthesized generic arguments");
            return None;
        };
        let mut tys = Vec::new();
        for g in self.ast.list(l).to_vec() {
            match g {
                // (G209: a const argument, `len::<3>()`, `f::<{ N }>()`:
                // a length carrier `[(); n]`)
                ast::GenericArg::Const(e) => tys.push(Err(Err(e))),
                ast::GenericArg::Type(x) => tys.push(match self.ast[x].kind {
                    ast::TyKind::Path(p) if self.s.const_param_path(self.ast, p, self.scope).is_some() => Err(Ok(p)),
                    _ => Ok(x),
                }),
                ast::GenericArg::Lifetime(_) => {}
                _ => {
                    self.s.unsupported(self.file, sp, "this generic argument");
                    return None;
                }
            }
        }
        if tys.len() > n || exact && tys.len() != n {
            let m = cat(&["wrong number of generic arguments: expected ", &crate::sema::num(n as u64), ", found ", &crate::sema::num(tys.len() as u64)]);
            self.err(sp, "E0107", m);
            return None;
        }
        let mut out = Vec::new();
        for x in tys {
            let t = match x {
                Ok(x) => self.s.resolve_ty(self.ast, x, self.scope, self.self_ty, self.file, Some(&mut self.inf)),
                Err(c) => {
                    let i = match c {
                        Ok(p) => self.s.const_param_path(self.ast, p, self.scope),
                        Err(e) => self.s.const_param(self.ast, self.peel(e), self.scope),
                    };
                    let n = match (i, c) {
                        (Some(i), _) => crate::ty::LENP + i,
                        (None, Err(e)) => match self.s.eval_in(self.ast, e, self.scope, self.self_ty, self.file, self.s.p.usize_) {
                            Some(CVal::Int(v)) => v as u32,
                            _ => 0,
                        },
                        _ => 0,
                    };
                    let unit = self.s.p.unit;
                    self.mk(TyKind::Array(unit, n))
                }
            };
            out.push(t);
        }
        Some(out)
    }

    /// A definition used as a value.
    fn def_value(&mut self, e: ExprId, d: Def) -> TyId {
        let sp = self.ast[e].sp;
        match d {
            Def::Fn(f) => {
                self.t.res[e.index()] = Res::Fn(f);
                self.mk(TyKind::FnDef(f, Vec::new()))
            }
            Def::Const(c) => {
                self.t.res[e.index()] = Res::Const(c);
                if self.s.consts[c.0 as usize].mutable && self.unsafe_depth == 0 {
                    self.err(sp, "E0133", String::from("use of mutable static is unsafe and requires unsafe function or block"));
                }
                // make sure it evaluates (and reports) now, unless it is
                // computed at run time (G242)
                if self.s.const_init(c).is_none() {
                    self.s.const_value(c);
                }
                self.s.consts[c.0 as usize].ty
            }
            Def::Variant(a, v) => {
                self.t.res[e.index()] = Res::Ctor(a, v);
                let (t, args) = self.adt_new(sp, a);
                match self.s.adtinfo[a.0 as usize].ctors[v as usize] {
                    CtorKind::Unit => t,
                    CtorKind::Tuple => {
                        let n = self.s.tcx.adt(a).variants[v as usize].fields.len();
                        let ps: Vec<TyId> = (0..n).map(|i| self.s.tcx.field_ty(a, &args, v, i as u32)).collect();
                        self.mk(TyKind::FnPtr(ps, t))
                    }
                    CtorKind::Named => {
                        self.err(sp, "E0533", String::from("expected value, found struct variant"));
                        self.err_ty()
                    }
                }
            }
            Def::Exit => {
                self.t.res[e.index()] = Res::Exit;
                let p = self.s.p;
                self.mk(TyKind::FnPtr(alloc::vec![p.i32_], p.never))
            }
            // an impl's const parameter (plan 3.9), G153: its value, a usize
            Def::Prim(t) if matches!(self.kind_of(t), Some(TyKind::Param(_))) => {
                let Some(TyKind::Param(i)) = self.kind_of(t) else { return self.err_ty() };
                self.t.res[e.index()] = Res::ConstParam(i);
                self.s.p.usize_
            }
            Def::Mod(_) | Def::Adt(_) | Def::Prim(_) | Def::TyAlias(_) | Def::Trait(_) => {
                self.err(sp, "E0423", String::from("expected value, found type or module"));
                self.err_ty()
            }
        }
    }

    fn need_int(&mut self, e: ExprId, t: TyId) {
        let t = self.sh(t);
        if self.inf.var_kind(t) == Some(VarKind::Int) || matches!(self.kind_of(t), Some(TyKind::Int(_))) || self.inf.var_kind(t) == Some(VarKind::Gen) {
            return;
        }
        let m = cat(&["expected an integer, found `", &self.tys(t), "`"]);
        self.err(self.ast[e].sp, "E0308", m);
    }

    fn op_name(op: AB) -> &'static str {
        match op {
            AB::Add => "add",
            AB::Sub => "subtract",
            AB::Mul => "multiply",
            AB::Div => "divide",
            AB::Rem => "calculate the remainder of",
            AB::BitAnd | AB::BitOr | AB::BitXor => "apply a bitwise operator to",
            AB::Shl | AB::Shr => "shift",
            _ => "compare",
        }
    }

    fn op_err(&mut self, sp: Sp, op: AB, a: TyId, b: TyId) {
        let num = |ck: &Self, t: TyId| {
            let t = ck.sh(t);
            matches!(ck.inf.var_kind(t), Some(VarKind::Int | VarKind::Float)) || matches!(ck.kind_of(t), Some(TyKind::Int(_) | TyKind::Float(_)))
        };
        if num(self, a) && num(self, b) {
            // rustc: the operator's impl for `a` wants `a` on the right too
            self.mismatch(sp, a, b);
            return;
        }
        let m = cat(&["cannot ", Self::op_name(op), " `", &self.tys(a), "` and `", &self.tys(b), "`"]);
        self.err(sp, "E0369", m);
    }

    /// Whether `t` supports arithmetic `op` (after unification).
    fn arith_ok(&mut self, sp: Sp, op: AB, t: TyId) -> bool {
        let t = self.sh(t);
        let ok = match self.inf.var_kind(t) {
            Some(VarKind::Int) | Some(VarKind::Gen) | Some(VarKind::Diverging) => true,
            Some(VarKind::Float) => !matches!(op, AB::BitAnd | AB::BitOr | AB::BitXor | AB::Shl | AB::Shr),
            None => match self.s.tcx.kind(t) {
                TyKind::Int(_) => true,
                TyKind::Float(_) => !matches!(op, AB::BitAnd | AB::BitOr | AB::BitXor | AB::Shl | AB::Shr),
                TyKind::Bool => matches!(op, AB::BitAnd | AB::BitOr | AB::BitXor),
                _ => false,
            },
        };
        if !ok {
            let m = cat(&["cannot ", Self::op_name(op), " `", &self.tys(t), "` values"]);
            self.err(sp, "E0369", m);
        }
        ok
    }

    /// Derefs needed to turn `&&i32` into `i32` for arithmetic on refs.
    fn deref_scalar(&mut self, e: ExprId, t: TyId) -> TyId {
        let mut t = self.sh(t);
        let mut n = 0u8;
        while let Some(TyKind::Ref(_, x)) = self.kind_of(t) {
            let xs = self.sh(x);
            let scalar = matches!(self.inf.var_kind(xs), Some(VarKind::Int) | Some(VarKind::Float))
                || matches!(self.kind_of(xs), Some(TyKind::Int(_)) | Some(TyKind::Float(_)) | Some(TyKind::Bool) | Some(TyKind::Char) | Some(TyKind::Ref(..)));
            if !scalar {
                break;
            }
            n += 1;
            t = xs;
        }
        if n > 0 {
            self.t.adj[e.index()] = Adjust { derefs: n, ..Adjust::default() };
        }
        t
    }

    /// Whether `t` is `&[T]` or `&mut [T]`.
    fn is_slice_ref(&mut self, t: TyId) -> bool {
        match self.kind_of(t) {
            Some(TyKind::Ref(_, x)) => matches!(self.kind_of(x), Some(TyKind::Slice(_))),
            _ => false,
        }
    }

    fn binary(&mut self, e: ExprId, op: AB, a: ExprId, b: ExprId, exp: Option<TyId>) -> TyId {
        let p = self.s.p;
        let sp = self.ast[e].sp;
        match op {
            AB::And | AB::Or => {
                self.expr_coerce(a, p.bool_);
                self.expr_coerce(b, p.bool_);
                p.bool_
            }
            AB::Eq | AB::Ne | AB::Lt | AB::Le | AB::Gt | AB::Ge => {
                self.compare(sp, op, a, b);
                p.bool_
            }
            _ => {
                // (not an `as` target's hint: G34)
                let hint = exp.filter(|&t| Some(t) != self.cast_to);
                // G179: a left-deep chain (`x + y + z ..`, which the parser
                // builds in a loop) is typed from its leftmost operand up, in
                // a loop: a recursion per term was ~450 B of board stack each
                let mut spine = Vec::new();
                let mut x = a;
                while let ExprKind::Binary(o, xa, xb) = self.ast[x].kind {
                    if matches!(o, AB::And | AB::Or | AB::Eq | AB::Ne | AB::Lt | AB::Le | AB::Gt | AB::Ge) {
                        break;
                    }
                    spine.push((x, o, xa, xb));
                    x = xa;
                }
                let mut ta = self.expr(x, hint);
                while let Some((x, o, xa, xb)) = spine.pop() {
                    ta = self.arith(x, o, xa, xb, ta);
                    self.t.ty[x.index()] = ta;
                }
                self.arith(e, op, a, b, ta)
            }
        }
    }

    /// `a op b` for an arithmetic operator, `a` already typed (`ta`).
    fn arith(&mut self, e: ExprId, op: AB, a: ExprId, b: ExprId, ta: TyId) -> TyId {
        let sp = self.ast[e].sp;
        let ta = self.deref_scalar(a, ta);
        match super::bin_which(op, false) {
            Some(w) if self.overloadable(ta) => {
                // `a + b`: `<A as Add<B>>::Output`
                return match self.op_rhs(b, w, ta) {
                    Ok(args) => args[1],
                    Err(tb) => self.op_output(sp, op, w, ta, &[tb]),
                };
            }
            _ => {}
        }
        if matches!(op, AB::Shl | AB::Shr) {
            let tb = self.expr(b, None);
            let tb = self.deref_scalar(b, tb);
            self.need_int(a, ta);
            self.need_int(b, tb);
            return ta;
        }
        let tb = self.expr(b, Some(ta));
        let tb = self.deref_scalar(b, tb);
        if !self.unify(ta, tb) {
            self.op_err(sp, op, ta, tb);
            return ta;
        }
        self.arith_ok(sp, op, ta);
        ta
    }

    /// Whether an operator on `t` goes through its std::ops trait: an ADT,
    /// a type parameter, a reference left after `deref_scalar` (not a
    /// scalar, nor an inference variable).
    fn overloadable(&mut self, t: TyId) -> bool {
        matches!(self.kind_of(t), Some(TyKind::Adt(..) | TyKind::Param(_) | TyKind::Ref(..)))
    }

    /// The right operand `b` of std::ops trait `which` on `t`: with one impl
    /// (or bound) that may apply, a coercion to its Rhs (rustc's: `s + &t`,
    /// `&String` to `&str`), and its arguments; else `b`'s own type, for
    /// `op_args` to choose by.
    fn op_rhs(&mut self, b: ExprId, which: usize, t: TyId) -> Result<Vec<TyId>, TyId> {
        let rv = self.inf.new_var(VarKind::Gen);
        match self.ops_args(t, which, &[rv]) {
            Some(args) => {
                self.expr_coerce(b, rv);
                Ok(args)
            }
            None => Err(self.expr(b, None)),
        }
    }

    /// std::ops trait `which`'s arguments for `t` when its Rhs is `pre`
    /// (`ops_args` takes the one impl for `t` whatever its Rhs).
    fn op_args(&mut self, t: TyId, which: usize, pre: &[TyId]) -> Option<Vec<TyId>> {
        let args = self.ops_args(t, which, pre)?;
        pre.iter().zip(args.iter()).all(|(&x, &y)| self.unify(x, y)).then_some(args)
    }

    /// The Output of std::ops trait `which` for `t` with Rhs `pre`; with no
    /// impl or bound, E0369 (E0600 for a unary operator, `pre` empty).
    fn op_output(&mut self, sp: Sp, op: AB, which: usize, t: TyId, pre: &[TyId]) -> TyId {
        if let Some(out) = self.op_args(t, which, pre).and_then(|a| a.get(pre.len()).copied()) {
            return out;
        }
        match pre.first() {
            Some(&b) => self.op_err(sp, op, t, b),
            None => self.err(sp, "E0600", String::from("cannot apply this unary operator")),
        }
        self.err_ty()
    }

    /// Whether `t tr t` is defined (`tr` PartialEq or PartialOrd): a
    /// scalar, else `t: tr<t>` (an impl, a bound, or compiler-known). With
    /// inference variables left, an obligation, checked at the end.
    fn cmp_ok(&mut self, tr: Option<u32>, sp: Sp, t: TyId) -> bool {
        let st = self.sh(t);
        if is_var(st) || matches!(self.kind_of(st), Some(TyKind::Int(_) | TyKind::Float(_) | TyKind::Bool | TyKind::Char)) {
            return true;
        }
        let Some(tr) = tr else { return self.comparable(t, AB::Eq) };
        if self.inf.has_vars(&self.s.tcx, st) {
            self.obligs.push((sp, t, tr, alloc::vec![t]));
            return true;
        }
        let rt = self.inf.resolve(&mut self.s.tcx, st, st);
        self.s.implements(rt, tr, &[rt], &self.env, self.copy)
    }

    /// Whether `a tr b` (different types) has an impl: `A: tr<B>`.
    fn cmp_impl(&mut self, tr: Option<u32>, a: TyId, b: TyId) -> bool {
        let Some(tr) = tr else { return false };
        if self.inf.has_vars(&self.s.tcx, a) || self.inf.has_vars(&self.s.tcx, b) {
            return false;
        }
        let (ra, rb) = (self.inf.resolve(&mut self.s.tcx, a, a), self.inf.resolve(&mut self.s.tcx, b, b));
        self.s.implements(ra, tr, &[rb], &self.env, self.copy)
    }

    /// `a op b` for a comparison (`assert_eq!`'s too): PartialEq or
    /// PartialOrd, of the same type or by a user impl. The operand types.
    fn compare(&mut self, sp: Sp, op: AB, a: ExprId, b: ExprId) -> (TyId, TyId) {
        let mut ta = self.expr(a, None);
        let tb = self.expr(b, Some(ta));
        // `&[T] == &[T; N]` (either way round): rustc's `PartialEq<[B; N]>
        // for [A]`; here, the array side unsized
        // (G76: only when the other side is a reference too: `coerce`
        // reports its mismatch, and `v == &s[..]` or `&s[..] == [1, 2]`
        // is a std impl's, below)
        let mixed = matches!(op, AB::Eq | AB::Ne) && !self.unify(ta, tb) && {
            let (sa, sb) = (self.is_slice_ref(ta), self.is_slice_ref(tb));
            let (ra, rb) = (matches!(self.kind_of(ta), Some(TyKind::Ref(..))), matches!(self.kind_of(tb), Some(TyKind::Ref(..))));
            if sa && !sb && rb && self.coerce(b, tb, ta) {
                true
            } else if sb && !sa && ra && self.coerce(a, ta, tb) {
                ta = tb;
                true
            } else {
                false
            }
        };
        let is_eq = matches!(op, AB::Eq | AB::Ne);
        // `==`, `!=`: PartialEq; `<` and friends: PartialOrd
        let tr = if is_eq { self.s.peq_trait } else { self.s.pord_trait };
        let ops = match op {
            AB::Eq => "==",
            AB::Ne => "!=",
            AB::Lt => "<",
            AB::Le => "<=",
            AB::Gt => ">",
            _ => ">=",
        };
        let no_op = |s: &mut Self, t: TyId| {
            let m = cat(&["binary operation `", ops, "` cannot be applied to type `", &s.tys(t), "`"]);
            s.err(sp, "E0369", m);
        };
        if !mixed && !self.unify(ta, tb) {
            // `&s == t` (String, str): core's `PartialEq<&B> for &A` (and
            // PartialOrd's), as `A: PartialEq<B>` past equal references
            let (mut pa, mut pb) = (ta, tb);
            while let (Some(TyKind::Ref(_, x)), Some(TyKind::Ref(_, y))) = (self.kind_of(pa), self.kind_of(pb)) {
                (pa, pb) = (x, y);
            }
            // `s == "abc"`: a user `impl PartialEq<B> for A`
            if self.cmp_impl(tr, ta, tb) || pa != ta && self.cmp_impl(tr, pa, pb) || self.cmp_cross(sp, tr, ta, tb) {
                return (ta, tb);
            }
            // no `PartialEq<_>` for the left side at all: rustc's E0369
            if !self.cmp_any(tr, ta) {
                no_op(self, ta);
                return (ta, tb);
            }
            if !self.cmp_mismatch(tr, sp, b, ta, tb, true) {
                let m = cat(&["mismatched types: expected `", &self.tys(ta), "`, found `", &self.tys(tb), "`"]);
                self.err(self.ast[b].sp, "E0308", m);
            }
            return (ta, tb);
        }
        if is_eq && !mixed || !is_eq && !self.comparable(ta, op) {
            if !self.cmp_ok(tr, sp, ta) && !self.cmp_mismatch(tr, sp, b, ta, ta, false) {
                no_op(self, ta);
            }
            return (ta, tb);
        }
        if !self.comparable(ta, op) {
            no_op(self, ta);
        }
        (ta, tb)
    }

    /// `s == 0` with `impl PartialEq<i32> for S`: a side still inferred
    /// (G76: the left one too, `&[1, 2][..] == v`, when its head is
    /// known), the one user impl whose Self and Rhs may be `a` and `b`
    /// fixes it.
    fn cmp_cross(&mut self, sp: Sp, tr: Option<u32>, a: TyId, b: TyId) -> bool {
        let Some(tr) = tr else { return false };
        let (va, vb) = (self.inf.has_vars(&self.s.tcx, a), self.inf.has_vars(&self.s.tcx, b));
        if !vb && (!va || is_var(self.sh(a))) {
            return false;
        }
        let [i] = self.impls_for(tr, a, &[b])[..] else { return false };
        let (iv, _, ok) = self.impl_at(i, a, &[b]);
        // G203: and its where-clauses (`&[u8] == [1, 2]`: G197's `T:
        // PartialEq<U>` makes the `{integer}` a u8)
        for bd in self.s.impls[i].bounds.clone() {
            let t = self.s.tcx.subst(bd.ty, &iv);
            let xs = bd.args.iter().map(|&x| self.s.tcx.subst(x, &iv)).collect();
            self.obligs.push((sp, t, bd.tr, xs));
        }
        ok
    }

    /// The impls of `tr` that may apply to `t`, by Self and by the trait
    /// arguments `args` (a prefix; none: any).
    fn impls_for(&mut self, tr: u32, t: TyId, args: &[TyId]) -> Vec<usize> {
        let mut v: Vec<usize> = (0..self.s.impls.len())
            .filter(|&i| {
                // (the head first: a library impl decodes only if it may apply)
                self.s.impls.tr(i) == tr && self.may_match(self.s.impls.self_ty(i), t) && self.s.impls[i].trait_args.iter().zip(args.iter()).all(|(&p, &a)| self.may_match(p, a))
            })
            .collect();
        // (not one whose bounds fail for a known `t`: a blanket impl
        // beside a type's own, or beside a parameter's bound)
        if !self.inf.has_vars(&self.s.tcx, t) {
            let t = self.inf.resolve(&mut self.s.tcx, t, t);
            let known: Vec<Option<TyId>> = args.iter().map(|&a| (!self.inf.has_vars(&self.s.tcx, a)).then(|| self.inf.resolve(&mut self.s.tcx, a, a))).collect();
            v.retain(|&i| !self.s.impl_fails_at(i, t, &known, &self.env, self.copy));
        } else if !is_var(self.sh(t)) {
            // `Vec<{integer}>`: a blanket `impl<I: Iterator> .. for I`
            // can't apply when no impl of its bound's trait may be for
            // the type (and no builtin or bound supplies it)
            v.retain(|&i| !self.blanket_fails(i, t));
        }
        v
    }

    /// Whether impl `i` surely doesn't apply to inferred `t`: a bound on a
    /// parameter its self type binds to a known head may not hold (a
    /// blanket's, or G121's `impl AsRef<U> for &mut T where T: AsRef<U>`
    /// at `&mut Option<{integer}>`; only those shapes: `may_hold` doesn't
    /// know every compiler-known impl, derive(Hash)'s, of an ADT's bound).
    fn blanket_fails(&self, i: usize, t: TyId) -> bool {
        let st = self.s.impls.self_ty(i);
        let mut binds = alloc::vec![None; self.s.impls.generics(i) as usize];
        if !self.may_bind(st, t, &mut binds) {
            return false;
        }
        // (G220: any self type, `impl<I: Marker> It for Box<I>` at
        // `Box<{integer}>`: a literal's type is an integer type)
        self.s.impls[i].bounds.iter().any(|b| match *self.s.tcx.kind(b.ty) {
            TyKind::Param(p) => binds.get(p as usize).copied().flatten().is_some_and(|x| {
                let x = self.sh(x);
                (!is_var(x) || matches!(self.inf.var_kind(x), Some(VarKind::Int | VarKind::Float))) && !self.may_hold(b.tr, x, 2)
            }),
            _ => false,
        })
    }

    /// Whether `t: tr` may hold (an inferred `t`): a builtin or a bound
    /// may supply it, or an impl that may match `t` and whose bounds on
    /// what its self type binds may hold in turn (to `depth` levels, as
    /// rustc's evaluate_predicate_recursively: `&mut Vec<_>: Iterator`
    /// fails through `impl Iterator for &mut I`'s `Vec<_>: Iterator`).
    fn may_hold(&self, tr: u32, t: TyId, depth: u32) -> bool {
        let s = &*self.s;
        if tr == super::traits::COPY || s.compiler_known(tr) || self.env.iter().any(|e| e.tr == tr) {
            return true;
        }
        (0..s.impls.len()).any(|j| {
            if s.impls.tr(j) != tr {
                return false;
            }
            let mut binds = alloc::vec![None; s.impls.generics(j) as usize];
            self.may_bind(s.impls.self_ty(j), t, &mut binds) && (depth == 0 || s.impls[j].bounds.iter().all(|b| match *s.tcx.kind(b.ty) {
                TyKind::Param(q) => binds.get(q as usize).copied().flatten().is_none_or(|bt| self.may_hold(b.tr, bt, depth - 1)),
                _ => true,
            }))
        })
    }

    /// may_match, binding the impl parameters of `pat` (below
    /// `binds.len()`) to the parts of `t` they match.
    fn may_bind(&self, pat: TyId, t: TyId, binds: &mut [Option<TyId>]) -> bool {
        if let TyKind::Param(q) = *self.s.tcx.kind(pat) {
            if let Some(b) = binds.get_mut(q as usize) {
                b.get_or_insert(t);
            }
            return true;
        }
        let Some(kt) = self.kind_of(t) else { return self.may_match(pat, t) };
        match (self.s.tcx.kind(pat).clone(), kt) {
            (TyKind::Ref(m, x), TyKind::Ref(n, y)) | (TyKind::RawPtr(m, x), TyKind::RawPtr(n, y)) => m == n && self.may_bind(x, y, binds),
            (TyKind::Adt(a, xs), TyKind::Adt(b, ys)) => a == b && xs.iter().zip(ys.iter()).all(|(&x, &y)| self.may_bind(x, y, binds)),
            _ => self.may_match(pat, t),
        }
    }

    /// Of several `hits`, the impls whose whole header unifies with `t` and
    /// `args`, each tried on a copy of the variables (`impls_for` matches
    /// each position alone: `impl<T> From<T> for T` may match `S:
    /// From<Option<_>>`, but doesn't unify).
    fn unifying(&mut self, hits: Vec<usize>, t: TyId, args: &[TyId]) -> Vec<usize> {
        if hits.len() < 2 {
            return hits;
        }
        // each impl tried, then its bindings undone (no copy of the
        // body's variables per try)
        let saved = self.inf.snapshot();
        let mut out = Vec::new();
        for i in hits {
            if self.impl_at(i, t, args).2 {
                out.push(i);
            }
            self.inf.rollback(saved);
        }
        self.inf.release();
        out
    }

    /// Impl `i` at fresh variables: its self type unified with `t`, its
    /// trait arguments with `args` (as many as there are). The variables,
    /// the trait arguments, and whether all unified.
    fn impl_at(&mut self, i: usize, t: TyId, args: &[TyId]) -> (Vec<TyId>, Vec<TyId>, bool) {
        let mut iv: Vec<TyId> = (0..self.s.impls[i].generics).map(|_| self.inf.new_var(VarKind::Gen)).collect();
        // its const parameters first (plan 3.9: a length is no variable)
        let mut lens = alloc::vec![None; iv.len()];
        self.bind_lens(self.s.impls[i].self_ty, t, &mut lens);
        for (&p, &a) in self.s.impls[i].trait_args.clone().iter().zip(args) {
            self.bind_lens(p, a, &mut lens);
        }
        // a const parameter whose array is still a variable: the types
        // with its length are left to that variable
        let mut open = 0u64;
        for (j, (v, l)) in iv.iter_mut().zip(lens).enumerate() {
            match l {
                Some(c) => *v = c,
                None => open |= 1u64 << j.min(63),
            }
        }
        let pat = self.s.impls[i].self_ty;
        let mut ok = if super::traits::any_marker(&self.s.tcx, pat, open) {
            self.may_match(pat, t)
        } else {
            let st = self.s.tcx.subst(pat, &iv);
            self.unify(st, t)
        };
        let mut ta = Vec::new();
        for (j, x) in self.s.impls[i].trait_args.clone().into_iter().enumerate() {
            let a = args.get(j).copied().unwrap_or_else(|| self.inf.new_var(VarKind::Gen));
            if super::traits::any_marker(&self.s.tcx, x, open) {
                ok &= self.may_match(x, a);
                ta.push(a);
            } else {
                let x = self.s.tcx.subst(x, &iv);
                ok &= self.unify(a, x);
                ta.push(x);
            }
        }
        (iv, ta, ok)
    }

    /// G209: `f`'s const parameters (`[T; N]` in its signature) not given
    /// at a call: length variables, for the arguments or the expected type
    /// to decide. `targs` shallow after, so `subst` sees the carriers.
    #[inline(never)]
    fn const_slots(&mut self, f: FnId, targs: &mut [TyId]) {
        let (ps, r) = self.s.sig_of(f, &[]);
        for j in 0..targs.len().min(64) {
            let t = self.sh(targs[j]);
            if is_var(t) && ps.iter().chain([&r]).any(|&p| super::traits::any_marker(&self.s.tcx, p, 1u64 << j)) {
                let (unit, n) = (self.s.p.unit, self.inf.new_len());
                let c = self.mk(TyKind::Array(unit, n));
                self.unify(t, c);
            }
            targs[j] = self.sh(targs[j]);
        }
    }

    /// The arrays of `t` where `pat` has a const parameter's length
    /// (`[T; N]`): each the carrier of its parameter, in `out`.
    fn bind_lens(&self, pat: TyId, t: TyId, out: &mut [Option<TyId>]) {
        let t = self.sh(t);
        if is_var(t) {
            return;
        }
        match (self.s.tcx.kind(pat), self.s.tcx.kind(t)) {
            (&TyKind::Array(x, n), &TyKind::Array(y, _)) => {
                if let Some(o) = n.checked_sub(crate::ty::LENP).and_then(|i| out.get_mut(i as usize)) {
                    *o = Some(t);
                }
                self.bind_lens(x, y, out);
            }
            (&TyKind::Ref(_, x) | &TyKind::RawPtr(_, x) | &TyKind::Slice(x), &TyKind::Ref(_, y) | &TyKind::RawPtr(_, y) | &TyKind::Slice(y)) => self.bind_lens(x, y, out),
            (TyKind::Adt(_, xs) | TyKind::Tuple(xs), TyKind::Adt(_, ys) | TyKind::Tuple(ys)) => {
                for (&x, &y) in xs.clone().iter().zip(ys.clone().iter()) {
                    self.bind_lens(x, y, out);
                }
            }
            _ => {}
        }
    }

    /// `a tr b` without an impl, rustc's errors when `a` has some (user
    /// impls, and with `derived` a derived one): several, "can't compare";
    /// one user impl, E0308 against its Rhs. False when neither applies.
    fn cmp_mismatch(&mut self, tr: Option<u32>, sp: Sp, b: ExprId, ta: TyId, tb: TyId, derived: bool) -> bool {
        let Some(tr) = tr else { return false };
        let us = self.impls_for(tr, ta, &[]);
        let n = us.len() + (derived && self.derived_head(tr, ta)) as usize;
        if n > 1 {
            let m = cat(&["can't compare `", &self.tys(ta), "` with `", &self.tys(tb), "`"]);
            self.err(sp, "E0277", m);
            return true;
        }
        let [i] = us[..] else { return false };
        let Some(&rhs) = self.s.impls[i].trait_args.first() else { return false };
        let m = cat(&["mismatched types: expected `", &self.tys(rhs), "`, found `", &self.tys(tb), "`"]);
        self.err(self.ast[b].sp, "E0308", m);
        true
    }

    /// Whether `t` may be `tr<_>` for some right side: `t tr t`, or a user
    /// impl whose Self may be `t`.
    fn cmp_any(&mut self, tr: Option<u32>, t: TyId) -> bool {
        let Some(trr) = tr else { return true };
        let st = self.sh(t);
        if self.inf.has_vars(&self.s.tcx, st) || self.cmp_ok(tr, Sp::default(), st) {
            return true;
        }
        !self.impls_for(trr, st, &[]).is_empty()
    }

    /// Whether `==` (or `<`) is defined on `t` in the subset.
    fn comparable(&mut self, t: TyId, op: AB) -> bool {
        let t = self.sh(t);
        if is_var(t) {
            return true;
        }
        let eq = matches!(op, AB::Eq | AB::Ne);
        match self.s.tcx.kind(t).clone() {
            TyKind::Int(_) | TyKind::Float(_) | TyKind::Bool | TyKind::Char => true,
            TyKind::Tuple(ts) => eq && ts.iter().all(|&x| self.comparable(x, op)),
            TyKind::Ref(_, x) => {
                let x = self.sh(x);
                if !is_var(x) && *self.s.tcx.kind(x) == TyKind::Str {
                    return eq;
                }
                self.comparable(x, op)
            }
            TyKind::Adt(a, args) => {
                if !eq || !self.s.adtinfo[a.0 as usize].derive_eq || !args.iter().all(|&x| self.comparable(x, op)) {
                    return false;
                }
                // derive's `impl PartialEq` needs every field comparable
                let nv = self.s.tcx.adt(a).variants.len() as u32;
                for v in 0..nv {
                    let nf = self.s.tcx.adt(a).variants[v as usize].fields.len() as u32;
                    for i in 0..nf {
                        let ft = self.s.tcx.field_ty(a, &args, v, i);
                        if ft != t && !self.comparable(ft, op) {
                            return false;
                        }
                    }
                }
                true
            }
            TyKind::Array(x, _) | TyKind::Slice(x) => eq && self.comparable(x, op),
            _ => false,
        }
    }

    fn unary(&mut self, e: ExprId, op: AU, x: ExprId, exp: Option<TyId>) -> TyId {
        let sp = self.ast[e].sp;
        match op {
            AU::Deref => {
                let t = self.expr(x, None);
                let d = match self.kind_of(t) {
                    Some(TyKind::RawPtr(_, i)) => Some(i),
                    Some(_) => self.deref_once(t),
                    None => None,
                };
                match d {
                    Some(i) => i,
                    None => {
                        let m = cat(&["type `", &self.tys(t), "` cannot be dereferenced"]);
                        self.err(sp, "E0614", m);
                        self.err_ty()
                    }
                }
            }
            AU::Neg => {
                if let ExprKind::Lit(_) = self.ast[x].kind {
                    self.neg_lits.push(x);
                }
                let t = self.expr(x, exp);
                let t = self.deref_scalar(x, t);
                if self.overloadable(t) {
                    return self.op_output(sp, AB::Sub, 9, t, &[]);
                }
                let ts = self.sh(t);
                let ok = match self.inf.var_kind(ts) {
                    Some(_) => true,
                    None => match self.s.tcx.kind(ts) {
                        TyKind::Int(it) => it.signed(),
                        TyKind::Float(_) => true,
                        _ => false,
                    },
                };
                if !ok {
                    let m = cat(&["cannot apply unary operator `-` to type `", &self.tys(t), "`"]);
                    self.err(sp, "E0600", m);
                }
                t
            }
            AU::Not => {
                let t = self.expr(x, exp);
                let t = self.deref_scalar(x, t);
                if self.overloadable(t) {
                    return self.op_output(sp, AB::Sub, 10, t, &[]);
                }
                let ts = self.sh(t);
                let ok = match self.inf.var_kind(ts) {
                    Some(VarKind::Float) => false,
                    Some(_) => true,
                    None => matches!(self.s.tcx.kind(ts), TyKind::Int(_) | TyKind::Bool),
                };
                if !ok {
                    let m = cat(&["cannot apply unary operator `!` to type `", &self.tys(t), "`"]);
                    self.err(sp, "E0600", m);
                }
                t
            }
        }
    }

    fn cast(&mut self, e: ExprId, x: ExprId, ty: ast::TyId) -> TyId {
        let to = self.s.resolve_ty(self.ast, ty, self.scope, self.self_ty, self.file, Some(&mut self.inf));
        let hint = match self.kind_of(to) {
            Some(TyKind::Int(_)) => Some(to),
            Some(TyKind::Float(_)) if matches!(self.ast[x].kind, ExprKind::Lit(ast::Lit { kind: LitKind::Float, .. })) => Some(to),
            _ => None,
        };
        // the target is a hint (rustc's ExpectCastableToType): to a literal
        // (`300 as u8` is a u8, `-1 as u8` E0600) and a block's tail, but
        // not to a binary operation's operands (`binary`): `(3 - d) as u8`
        // with `d: i32` (G34), nor to an if's or a match's branches (G225)
        let outer = core::mem::replace(&mut self.cast_to, hint);
        let from = self.expr(x, hint);
        self.cast_to = outer;
        // `h.run(5u8) as u64`: a bound's projection decides `?R` first
        self.settle(from);
        let f = self.sh(from);
        if self.dyn_coerce(x, f, to) {
            return to;
        }
        let ok = match (self.inf.var_kind(f), self.kind_of(f), self.kind_of(to)) {
            (Some(VarKind::Int), _, Some(TyKind::Int(_) | TyKind::Float(_))) => true,
            (Some(VarKind::Float), _, Some(TyKind::Int(_) | TyKind::Float(_))) => true,
            (Some(VarKind::Int), _, Some(TyKind::Char)) => {
                let u8_ = self.s.p.u8_;
                self.unify(f, u8_)
            }
            (_, Some(TyKind::Int(_) | TyKind::Float(_)), Some(TyKind::Int(_) | TyKind::Float(_))) => true,
            (_, Some(TyKind::Bool | TyKind::Char), Some(TyKind::Int(_))) => true,
            (_, Some(TyKind::Int(crate::ty::IntTy::U8)), Some(TyKind::Char)) => true,
            (_, Some(TyKind::Adt(a, _)), Some(TyKind::Int(_))) => {
                let ad = self.s.tcx.adt(a);
                ad.kind == AdtKind::Enum && ad.variants.iter().all(|v| v.fields.is_empty())
            }
            (_, Some(TyKind::Ref(_, _) | TyKind::RawPtr(..)), Some(TyKind::RawPtr(..))) => true,
            // `0usize as *const T` and back: thin pointers only (E0606 for `*const [T]`)
            (Some(VarKind::Int), _, Some(TyKind::RawPtr(_, p))) | (_, Some(TyKind::Int(_)), Some(TyKind::RawPtr(_, p))) => self.thin(p),
            (_, Some(TyKind::RawPtr(_, p)), Some(TyKind::Int(_))) => self.thin(p),
            (_, Some(TyKind::FnDef(..)), Some(TyKind::FnPtr(..))) => true,
            // G232: a fn item or a fn pointer to an integer (its address;
            // rustc warns for a fn item, function_casts_as_integer) or to a
            // thin raw pointer. Not back: `0usize as fn()` stays E0605.
            (_, Some(TyKind::FnDef(..) | TyKind::FnPtr(..)), Some(TyKind::Int(_))) => true,
            (_, Some(TyKind::FnDef(..) | TyKind::FnPtr(..)), Some(TyKind::RawPtr(_, p))) => self.thin(p),
            _ => {
                if self.unify(f, to) {
                    true
                } else {
                    false
                }
            }
        };
        if !ok {
            let (code, m) = match self.kind_of(f) {
                Some(TyKind::Int(_) | TyKind::Float(_) | TyKind::Bool | TyKind::Char | TyKind::RawPtr(..)) | None => {
                    ("E0606", cat(&["casting `", &self.tys(from), "` as `", &self.tys(to), "` is invalid"]))
                }
                _ => ("E0605", cat(&["non-primitive cast: `", &self.tys(from), "` as `", &self.tys(to), "`"])),
            };
            if code == "E0606" && matches!(self.kind_of(to), Some(TyKind::Char)) {
                self.err(self.ast[e].sp, "E0604", String::from("only `u8` can be cast as `char`, not this type"));
            } else {
                self.err(self.ast[e].sp, code, m);
            }
        }
        to
    }

    fn thin(&mut self, p: TyId) -> bool {
        !self.unsized_ty(p)
    }

    /// G234: `t` unsized: str, a slice, a dyn, or a struct ending in one.
    fn unsized_ty(&mut self, t: TyId) -> bool {
        let t = self.sh(t);
        self.s.tcx.unsized_tail(t).is_some()
    }

    fn args(&mut self, call: ExprId, params: &[TyId], args: &[ExprId], what: &str) {
        if params.len() != args.len() {
            let m = cat(&[
                "this ",
                what,
                " takes ",
                &num(params.len() as u64),
                " argument",
                if params.len() == 1 { "" } else { "s" },
                " but ",
                &num(args.len() as u64),
                if args.len() == 1 { " argument was" } else { " arguments were" },
                " supplied",
            ]);
            self.err(self.ast[call].sp, "E0061", m);
        }
        // closure literals last (rustc's check_argument_types, two passes):
        // `call1(|c| c.f1, s)` knows c's type from `s`
        let mut order: Vec<usize> = Vec::with_capacity(args.len());
        for clo in [false, true] {
            order.extend((0..args.len()).filter(|&i| matches!(self.ast[self.peel(args[i])].kind, ExprKind::Closure(_)) == clo));
        }
        for i in order {
            let a = args[i];
            match params.get(i) {
                Some(&pt) => {
                    let outer = self.in_args;
                    // only the argument itself, not code inside it
                    self.in_args = matches!(self.ast[a].kind, ExprKind::Path(_) | ExprKind::Field(..) | ExprKind::Index(..) | ExprKind::Unary(AU::Deref, _) | ExprKind::Paren(_));
                    self.expr_coerce(a, pt);
                    self.in_args = outer;
                }
                None => {
                    self.expr(a, None);
                }
            }
        }
    }

    /// G223: rustc's expected_inputs_for_expected_output, where it decides
    /// a coercion: `Box::new(Box::new(7..9))` at `Box<Box<dyn It>>` checks
    /// the inner call at `Box<dyn It>` (so it coerces there). A parameter
    /// the expected type fixes to a sized type with a dyn in it is the
    /// argument's target; an unsized one is a hint only (rustc's
    /// rvalue_hint: `Box::new(S)` at `Box<dyn It>` is checked at its T).
    #[inline(never)]
    fn expected_inputs(&mut self, ps: &[TyId], r: TyId, exp: Option<TyId>) -> Vec<TyId> {
        let mut out = ps.to_vec();
        let Some(x) = exp else { return out };
        if !self.inf.has_vars(&self.s.tcx, r) || !self.has_dyn(x) {
            return out;
        }
        let saved = self.inf.snapshot();
        if self.unify(r, x) {
            for k in 0..out.len() {
                let p = out[k];
                if !self.inf.has_vars(&self.s.tcx, p) {
                    let t = self.inf.resolve(&mut self.s.tcx, p, p);
                    if t != p && self.has_dyn(t) && !matches!(self.s.tcx.kind(t), TyKind::Dyn(..) | TyKind::Slice(_) | TyKind::Str) {
                        out[k] = t;
                    }
                }
            }
        }
        self.inf.rollback(saved);
        self.inf.release();
        out
    }

    /// Whether `t` (variables followed) has a dyn type in it.
    fn has_dyn(&self, t: TyId) -> bool {
        match self.kind_of(t) {
            Some(TyKind::Dyn(..)) => true,
            Some(TyKind::Ref(_, x) | TyKind::RawPtr(_, x) | TyKind::Array(x, _) | TyKind::Slice(x)) => self.has_dyn(x),
            Some(TyKind::Adt(_, xs) | TyKind::Tuple(xs)) => xs.iter().any(|&x| self.has_dyn(x)),
            _ => false,
        }
    }

    fn call(&mut self, e: ExprId, f: ExprId, args: ast::List<ExprId>, exp: Option<TyId>) -> TyId {
        let args: Vec<ExprId> = self.ast.list(args).to_vec();
        let ft = self.expr(f, None);
        let p = self.peel(f);
        // `keep(c)(1)`: the inner call's Res is its own callee's, not this one's
        let res = if matches!(self.ast[p].kind, ExprKind::Call(..)) { Res::None } else { self.t.res[p.index()] };
        // an `extern "C"` fn (3.8; rustc's E0133 for any unsafe fn)
        if let Res::Fn(fid) = res {
            if matches!(self.s.fninfo[fid.0 as usize].src, FnSrc::Extern) && self.unsafe_depth == 0 {
                let m = cat(&["call to unsafe function `", self.s.name(self.s.tcx.func(fid).name), "` is unsafe and requires unsafe block"]);
                self.err(self.ast[e].sp, "E0133", m);
            }
        }
        match res {
            Res::Fn(fid) => {
                self.t.res[e.index()] = Res::Fn(fid);
                let mut targs = match self.kind_of(ft) {
                    Some(TyKind::FnDef(_, a)) => a,
                    _ => Vec::new(),
                };
                self.const_slots(fid, &mut targs);
                let (ps, r) = self.sig_of(fid, &targs);
                // G124: `Box::new(|x| ..)` (an Rc's too) at an expected
                // `Box<dyn Fn*(..)>`: the dyn, for the closure's signature
                self.dyn_hint = match (&args[..], exp.and_then(|x| self.kind_of(x))) {
                    ([a], Some(TyKind::Adt(_, xs))) if matches!(self.ast[self.peel(*a)].kind, ExprKind::Closure(_)) => xs.first().copied(),
                    _ => None,
                };
                let eps = self.expected_inputs(&ps, r, exp);
                self.args(e, &eps, &args, "function");
                for (&p, &x) in ps.iter().zip(&eps) {
                    if p != x {
                        self.unify(p, x);
                    }
                }
                self.dyn_hint = None;
                return r;
            }
            Res::Ctor(a, v) => {
                self.t.res[e.index()] = Res::Ctor(a, v);
                if self.s.adtinfo[a.0 as usize].ctors[v as usize] != CtorKind::Tuple {
                    let m = String::from("expected function, found unit variant or struct");
                    self.err(self.ast[f].sp, "E0618", m);
                    return self.err_ty();
                }
                if let Some(TyKind::FnPtr(ps, r)) = self.kind_of(ft) {
                    if let Some(x) = exp {
                        self.unify(r, x);
                    }
                    self.args(e, &ps, &args, "enum variant");
                    return r;
                }
                return self.err_ty();
            }
            Res::Exit => {
                self.t.res[e.index()] = Res::Exit;
                let i32_ = self.s.p.i32_;
                self.args(e, &[i32_], &args, "function");
                return self.s.p.never;
            }
            _ => {}
        }
        match self.kind_of(ft) {
            Some(TyKind::FnPtr(ps, r)) => {
                self.args(e, &ps, &args, "function");
                r
            }
            Some(TyKind::FnDef(fid, targs)) => {
                self.t.res[e.index()] = Res::Fn(fid);
                let (ps, r) = self.sig_of(fid, &targs);
                self.args(e, &ps, &args, "function");
                r
            }
            _ => {
                if let Some(r) = self.call_fn_trait(e, f, ft, &args) {
                    return r;
                }
                for &a in args.iter() {
                    self.expr(a, None);
                }
                if self.s.errors == self.errors0 {
                    let m = cat(&["expected function, found `", &self.tys(ft), "`"]);
                    self.err(self.ast[f].sp, "E0618", m);
                }
                self.err_ty()
            }
        }
    }

    /// A closure expression (M6, docs/rsc-m6-closures-borrowck.md 4.10,
    /// 4.13): typed here, in its parent's tables. Its signature comes from
    /// its annotations and the pending `Fn*` bound on the expected type
    /// (rustc's deduce_closure_signature), which also forces its kind;
    /// `return`, `?` and labels are its own. Its captures and kind come
    /// with its IR (`ir::build`'s capture analysis).
    fn closure(&mut self, e: ExprId, c: ast::ClosureId, exp: Option<TyId>) -> TyId {
        let cl = self.ast[c];
        let ps: Vec<ast::ClosureParam> = self.ast.list(cl.params).to_vec();
        let (mut sig, mut kind): (Option<Vec<TyId>>, Option<crate::ty::ClosureKind>) = (None, None);
        if let Some(x) = exp.map(|x| self.sh(x)).filter(|&x| is_var(x)) {
            for o in self.obligs.iter() {
                let Some(k) = self.s.fn_kind(o.2) else { continue };
                if self.inf.shallow(o.1) == x {
                    sig.get_or_insert_with(|| o.3.clone());
                    kind = Some(kind.map_or(k, |j| if (j as u8) < k as u8 { j } else { k }));
                }
            }
        }
        // G124: an expected `dyn Fn*(A) -> R`'s (`&|x| ..` at `&dyn Fn(i64)
        // -> i64`; `Box::new(|x| ..)` at a Box of one, its hint)
        let exp = exp.filter(|&x| !is_var(self.sh(x))).or_else(|| self.dyn_hint.take()).or(exp);
        if let Some(TyKind::Dyn(tr, a)) = exp.and_then(|x| self.kind_of(x)) {
            if let Some(k) = self.s.fn_kind(tr) {
                sig = Some(a);
                kind = Some(k);
            }
        }
        // G80: an expected fn pointer's (rustc's deduce_sig_from_fn_ptr)
        if let Some(TyKind::FnPtr(ps, r)) = exp.and_then(|x| self.kind_of(x)) {
            sig = Some(alloc::vec![self.mk(TyKind::Tuple(ps)), r]);
        }
        // its inputs normalized first, as rustc's deduce_closure_signature:
        // `F: FnMut(Self::Item)` after an adapter is still `?A` (G26c)
        if let Some(a) = &sig {
            let a0 = a[0];
            self.settle(a0);
        }
        let want = match sig.as_ref().and_then(|a| self.kind_of(a[0])) {
            Some(TyKind::Tuple(ts)) => ts,
            _ => Vec::new(),
        };
        if sig.is_some() && want.len() != ps.len() {
            let m = cat(&["closure is expected to take ", &num(want.len() as u64), " arguments, but it takes ", &num(ps.len() as u64)]);
            self.err(self.ast[e].sp, "E0593", m);
        }
        let lo = self.t.vars.len() as u32;
        let mark = self.locals.len();
        let mut tys = Vec::new();
        for (i, p) in ps.iter().enumerate() {
            let t = match p.ty {
                Some(t) => self.s.resolve_ty(self.ast, t, self.scope, self.self_ty, self.file, Some(&mut self.inf)),
                None => self.inf.new_var(VarKind::Gen),
            };
            if let Some(&w) = want.get(i) {
                if !self.unify(t, w) {
                    self.mismatch(self.ast[p.pat].sp, w, t);
                }
            }
            self.pat_top(p.pat, t, false);
            tys.push(t);
        }
        let ret = match cl.ret {
            Some(t) => self.s.resolve_ty(self.ast, t, self.scope, self.self_ty, self.file, Some(&mut self.inf)),
            None => self.inf.new_var(VarKind::Gen),
        };
        if let Some(&o) = sig.as_ref().and_then(|a| a.get(1)) {
            self.unify(ret, o);
        }
        let saved = (core::mem::replace(&mut self.ret, ret), core::mem::take(&mut self.loops), self.in_closure);
        self.in_closure = true;
        self.expr_coerce(cl.body, ret);
        (self.ret, self.loops, self.in_closure) = saved;
        self.truncate_locals(mark);
        let id = crate::ty::ClosureId(self.s.tcx.closures.len() as u32);
        let cd = crate::ty::ClosureDef { parent: self.func, body: FnId(u32::MAX), kind: crate::ty::ClosureKind::Fn, upvars: Vec::new(), pending: true };
        self.s.tcx.closures.push(cd);
        let vars = (lo, self.t.vars.len() as u32);
        self.t.closures.push(ClosureTy { expr: e.index() as u32, id, params: tys, ret, kind, vars, is_move: cl.is_move });
        let g = self.s.tcx.func(self.func).generics;
        let args = (0..g).map(|i| self.mk(TyKind::Param(i))).collect();
        self.mk(TyKind::Closure(id, args))
    }

    /// `f(args)` with `f` (after derefs: rustc's overloaded call) a closure
    /// or a type parameter with an `Fn*` bound (the strongest: Fn, FnMut,
    /// FnOnce, as rustc tries them).
    fn call_fn_trait(&mut self, e: ExprId, f: ExprId, ft: TyId, args: &[ExprId]) -> Option<TyId> {
        self.settle(ft);
        for (i, st) in self.autoderef(ft).into_iter().enumerate() {
            let mut res = Res::None;
            let (k, ps, r) = match self.kind_of(st) {
                Some(TyKind::Closure(c, xs)) => {
                    let (ps, r) = self.closure_sig(c, &xs)?;
                    res = Res::FnTrait(None);
                    (None, ps, r)
                }
                // G80: a fn pointer or item through references (`f: &fn(u64)
                // -> u64`, `for f in fs.iter()`)
                Some(TyKind::FnPtr(ps, r)) => (None, ps, r),
                Some(TyKind::FnDef(fid, targs)) => {
                    res = Res::Fn(fid);
                    let (ps, r) = self.sig_of(fid, &targs);
                    (None, ps, r)
                }
                Some(TyKind::Param(_)) => {
                    let mut best: Option<(u8, TyId, TyId)> = None;
                    for b in self.env.iter() {
                        if let (Some(k), true) = (self.s.fn_kind(b.tr), b.ty == st) {
                            if best.is_none_or(|x| (k as u8) < x.0) {
                                best = Some((k as u8, b.args[0], b.args[1]));
                            }
                        }
                    }
                    let Some((k, tup, out)) = best else { continue };
                    let Some(TyKind::Tuple(ps)) = self.kind_of(tup) else { continue };
                    let k = [crate::ty::ClosureKind::Fn, crate::ty::ClosureKind::FnMut, crate::ty::ClosureKind::FnOnce][k as usize];
                    let mut ta = alloc::vec![st];
                    ta.extend_from_slice(&ps);
                    ta.push(out);
                    self.t.margs.push((e.index() as u32, ta));
                    res = Res::FnTrait(Some(k));
                    (Some(k), ps, out)
                }
                // `dyn Fn(A) -> R` (3.4.9): its call (mono's vtable slot)
                Some(TyKind::Dyn(tr, da)) if self.s.fn_kind(tr).is_some() && da.len() == 2 => {
                    let Some(TyKind::Tuple(ps)) = self.kind_of(da[0]) else { continue };
                    let k = self.s.fn_kind(tr);
                    let mut ta = alloc::vec![st];
                    ta.extend_from_slice(&ps);
                    ta.push(da[1]);
                    self.t.margs.push((e.index() as u32, ta));
                    res = Res::FnTrait(k);
                    (k, ps, da[1])
                }
                _ => continue,
            };
            self.t.adj[f.index()] = Adjust { derefs: i as u8, ..Adjust::default() };
            self.t.res[e.index()] = res;
            if k == Some(crate::ty::ClosureKind::FnMut) {
                self.mark_mut(f);
            }
            self.args(e, &ps, args, "function");
            return Some(r);
        }
        None
    }

    /// The signature of a callable type (a closure of this body, a fn item
    /// or pointer, through references), for an `Fn*` obligation.
    fn fn_sig_of(&mut self, t: TyId) -> Option<(Vec<TyId>, TyId)> {
        match self.kind_of(t)? {
            TyKind::Closure(c, xs) => self.closure_sig(c, &xs),
            TyKind::FnDef(f, a) => Some(self.sig_of(f, &a)),
            TyKind::FnPtr(ps, r) => Some((ps, r)),
            TyKind::Ref(_, x) => self.fn_sig_of(x),
            _ => None,
        }
    }

    /// A closure's signature: this body's, or another's once built (G35:
    /// returned as `impl Fn`).
    fn closure_sig(&mut self, c: crate::ty::ClosureId, xs: &[TyId]) -> Option<(Vec<TyId>, TyId)> {
        if let Some(x) = self.t.closures.iter().find(|x| x.id == c) {
            return Some((x.params.clone(), x.ret));
        }
        let cd = &self.s.tcx.closures[c.0 as usize];
        let b = (!cd.pending).then_some(cd.body)?;
        let (mut ps, r) = self.s.sig_of(b, xs);
        ps.remove(0);
        Some((ps, r))
    }

    /// `a..b` as a value: `Range<T>` (3.2.3).
    #[inline(never)]
    fn range_value(&mut self, a: ExprId, b: ExprId, exp: Option<TyId>, r: AdtId) -> TyId {
        let hint = match exp.and_then(|t| self.kind_of(t)) {
            Some(TyKind::Adt(x, xs)) if x == r => xs.first().copied(),
            _ => None,
        };
        let ta = self.expr(a, hint);
        let tb = self.expr(b, Some(ta));
        if !self.unify(ta, tb) {
            self.mismatch(self.ast[b].sp, ta, tb);
        }
        self.mk(TyKind::Adt(r, alloc::vec![ta]))
    }

    /// `for _ in iter` (contract 3.2.2): `IntoIterator::into_iter(iter)`,
    /// then `Iterator::next(&mut it)` (their margs at the loop, NEXT_KEY);
    /// the element type.
    #[inline(never)]
    fn for_iter(&mut self, e: ExprId, iter: ExprId) -> TyId {
        let te = self.expr(iter, None);
        let [Some(it), Some(next), Some(ii), Some(into), _] = self.s.iter_lang else {
            self.s.unsupported(self.file, self.ast[iter].sp, "a `for` loop over anything but a range `a..b` without std's Iterator");
            return self.err_ty();
        };
        let sp = self.ast[e].sp;
        let known = (!self.inf.has_vars(&self.s.tcx, te)).then(|| self.inf.resolve(&mut self.s.tcx, te, te));
        // (not with a closure in it, whose signature is in these tables:
        // `w.iter().map(|y| *y + 1)`, selected below as a method's, G26b)
        if known.is_some_and(|t| !self.s.mentions_pending(t) && self.s.select(t, ii, &[], &self.env, self.copy).is_none()) {
            let m = cat(&["`", &self.tys(te), "` is not an iterator"]);
            self.err(self.ast[iter].sp, "E0277", m);
            return self.err_ty();
        }
        let mut ty = te;
        let mut el = self.err_ty();
        for (k, tr, f) in [(e.index() as u32, ii, into), (e.index() as u32 | NEXT_KEY, it, next)] {
            let idx = self.s.traits[tr as usize].items.iter().position(|x| x.decl.0 == f).unwrap_or(0) as u32;
            let (d, a) = self.trait_item_args(tr, idx, ty, None);
            self.push_obligations(sp, d, &a);
            let r = self.sig_of(d, &a).1;
            self.t.margs.push((k, a));
            // into_iter's result; next's `Option<Item>`, its projection
            // decided before the body is checked (G26)
            self.settle(r);
            ty = r;
            if let Some(TyKind::Adt(_, xs)) = self.kind_of(r) {
                el = xs.first().copied().unwrap_or(el);
            }
        }
        el
    }

    fn peel(&self, mut e: ExprId) -> ExprId {
        while let ExprKind::Paren(x) = self.ast[e].kind {
            e = x;
        }
        e
    }

    /// Whether some impl of `tr`, or a bound, may be for `t`.
    fn has_impl_of(&self, tr: u32, t: TyId) -> bool {
        self.env.iter().any(|b| b.ty == t && b.tr == tr) || (0..self.s.impls.len()).any(|i| self.s.impls.tr(i) == tr && self.may_match(self.s.impls.self_ty(i), t))
    }

    /// `e` (a place) is used mutably, and so are the places it is made of
    /// (`v[i].x = 1`: `v[i]` and `v` too; `*b` and `b`).
    fn mark_mut(&mut self, mut e: ExprId) {
        loop {
            self.t.muts.push(e.index() as u32);
            e = match self.ast[e].kind {
                ExprKind::Paren(x) | ExprKind::Field(x, _) | ExprKind::Index(x, _) => x,
                // through a reference the referent's place isn't the
                // reference's (`*r = 1` doesn't need `r` mutable)
                ExprKind::Unary(AU::Deref, x) if !matches!(self.kind_of(self.t.ty[x.index()]), Some(TyKind::Ref(..) | TyKind::RawPtr(..))) => x,
                _ => return,
            };
        }
    }

    /// The autoderef steps of `t`: `t`, `*t`, `**t`, ...
    fn autoderef(&mut self, t: TyId) -> Vec<TyId> {
        let mut out = Vec::new();
        let mut t = self.sh(t);
        loop {
            out.push(t);
            match self.deref_once(t) {
                Some(x) if out.len() < 8 => t = self.sh(x),
                _ => break,
            }
        }
        out
    }

    /// `*t`'s type, for a reference, Box<T> (built in), or a Deref impl
    /// (std-lite's Vec and String among them); None if `t` doesn't deref.
    fn deref_once(&mut self, t: TyId) -> Option<TyId> {
        match self.kind_of(t)? {
            TyKind::Ref(_, x) => Some(x),
            TyKind::Adt(a, args) if Some(a) == self.s.lang_box => args.first().copied(),
            TyKind::RawPtr(..) => None,
            _ => self.overloaded(t, 0, &[]),
        }
    }

    /// `t`'s associated type for std::ops trait `which` (0 Deref, 2
    /// Index) with the trait's written arguments `pre` (Index's Idx): from
    /// a bound, or the one impl that may apply (its parameters inferred,
    /// its bounds obligations).
    fn overloaded(&mut self, t: TyId, which: usize, pre: &[TyId]) -> Option<TyId> {
        let tr = self.s.op_trait(which)?;
        let d = self.s.traits[tr as usize].declared as usize;
        self.ops_args(t, which, pre)?.get(d).copied()
    }

    /// `overloaded`'s trait arguments (all of them): `pre` only chooses
    /// between impls for `t` (one is unified with them).
    fn ops_args(&mut self, t: TyId, which: usize, pre: &[TyId]) -> Option<Vec<TyId>> {
        let tr = self.s.op_trait(which)?;
        let st = self.sh(t);
        if is_var(st) {
            return None;
        }
        // the one bound whose Rhs `pre` may be (`T: Add<i32> + Add<T>`:
        // `a + b` the second, `a + 1` the first; a fresh Rhs, either: none)
        let mut found = None;
        for i in 0..self.env.len() {
            let b = &self.env[i];
            if b.ty != st || b.tr != tr {
                continue;
            }
            if let (Some(&p), Some(&a)) = (pre.first(), b.args.first()) {
                if !self.rhs_may_be(a, p) {
                    continue;
                }
            }
            if found.is_some() {
                return None;
            }
            found = Some(i);
        }
        if let Some(i) = found {
            let args = self.env[i].args.clone();
            for (&x, &y) in pre.iter().zip(args.iter()) {
                self.unify(x, y);
            }
            return Some(args);
        }
        let mut hits = self.impls_for(tr, st, &[]);
        if hits.len() > 1 {
            hits = self.impls_for(tr, st, pre);
        }
        let [i] = hits[..] else { return None };
        let (iv, ta, _) = self.impl_at(i, st, pre);
        let sp = Sp::default();
        for b in self.s.impls[i].bounds.clone() {
            let bt = self.s.tcx.subst(b.ty, &iv);
            let ba = b.args.iter().map(|&x| self.s.tcx.subst(x, &iv)).collect();
            self.obligs.push((sp, bt, b.tr, ba));
        }
        Some(ta)
    }

    fn method_call(&mut self, e: ExprId, mc: ast::MethodCallId) -> TyId {
        let mc = self.ast[mc];
        let args: Vec<ExprId> = self.ast.list(mc.args).to_vec();
        let rt = self.expr(mc.recv, None);
        // a receiver still inferred (`Deref::deref(x).m()`: `&?Target`):
        // the pending obligations first (a projection fixes it); a field's
        // base too
        if self.inf.has_vars(&self.s.tcx, rt) && !self.obligs.is_empty() {
            self.select_pending();
        }
        let steps = self.autoderef(rt);
        let p = self.s.p;
        for (i, &st) in steps.iter().enumerate() {
            // by value: a `&self` (`&mut self`) method of X takes this `&X`
            // (`&mut X`) as it is (rustc probes this before autoref); G139:
            // a `self: Box<Self>` one this `Box<X>`, moved (Self = X; at a
            // `Box<dyn Tr>` a virtual call, 3.4.6)
            let recv = match self.kind_of(st) {
                // `&X` is copied; `&mut X` is reborrowed (`&mut *r`, two-phase)
                Some(TyKind::Ref(Mutbl::Not, x)) => Some((x, SelfKind::Ref, i, 0u8)),
                Some(TyKind::Ref(Mutbl::Mut, x)) => Some((x, SelfKind::RefMut, i + 1, 3)),
                Some(TyKind::Adt(b, bx)) if Some(b) == self.s.tcx.lang.boxed => Some((bx[0], SelfKind::Boxed, i, 0)),
                _ => None,
            };
            if let Some((x, want, di, ar)) = recv {
                if let Some(TyKind::Adt(a, _)) = self.kind_of(x) {
                    let hit = self.s.methods.iter().find(|me| me.adt == a && me.name == mc.name && me.self_kind == want && self.def_fits(me.def, x)).map(|me| me.def);
                    if let Some(Def::Fn(f)) = hit {
                        return self.method_found(e, &mc, &args, di, x, f, want, None, Some(ar));
                    }
                }
                let cands: Vec<_> = self.trait_cands(x, mc.name).into_iter().filter(|c| self.s.traits[c.0 as usize].items[c.1 as usize].self_kind == want).collect();
                if cands.len() > 1 {
                    let m = cat(&["multiple applicable items in scope: `", self.s.name(mc.name), "`"]);
                    self.err(mc.name_sp, "E0034", m);
                    for &a in args.iter() {
                        self.expr(a, None);
                    }
                    return self.err_ty();
                }
                if let Some((tr, idx, hint)) = cands.into_iter().next() {
                    let decl = self.s.traits[tr as usize].items[idx as usize].decl;
                    return self.method_found(e, &mc, &args, di, x, decl, want, Some((tr, idx, hint)), Some(ar));
                }
            }
            match self.kind_of(st) {
                Some(TyKind::Adt(a, _)) if Some(a) == self.s.formatter && matches!(self.s.sy.get(mc.name), b"write_str" | b"pad") => {
                    let b = if self.s.sy.get(mc.name) == b"pad" { Builtin::Pad } else { Builtin::WriteStr };
                    self.t.adj[mc.recv.index()] = Adjust { derefs: i as u8, autoref: 1, ..Adjust::default() };
                    self.t.res[e.index()] = Res::Builtin(b);
                    self.args(e, &[p.str_ref], &args, "method");
                    return self.s.fmt_result;
                }
                // (an associated fn without `self` is no method: the probe
                // goes on, `W::clone(orig)` beside a Deref to a Clone type)
                Some(TyKind::Adt(a, _)) => {
                    let m = self.s.methods.iter().find(|m| m.adt == a && m.name == mc.name && !matches!(m.self_kind, SelfKind::None | SelfKind::Boxed) && self.def_fits(m.def, st)).map(|m| (m.def, m.self_kind));
                    if let Some((Def::Fn(f), sk)) = m {
                        return self.method_found(e, &mc, &args, i, st, f, sk, None, None);
                    }
                }
                Some(TyKind::Str) | Some(TyKind::Slice(_)) | Some(TyKind::Array(..)) => {
                    let is_str = matches!(self.kind_of(st), Some(TyKind::Str));
                    let b = match self.s.sy.get(mc.name) {
                        b"len" => Some(Builtin::Len),
                        b"is_empty" => Some(Builtin::IsEmpty),
                        b"as_bytes" if is_str => Some(Builtin::AsBytes),
                        _ => None,
                    };
                    if let Some(b) = b {
                        let unsize = matches!(self.kind_of(st), Some(TyKind::Array(..)));
                        self.t.adj[mc.recv.index()] = Adjust { derefs: i as u8, autoref: 1, unsize, ..Adjust::default() };
                        self.t.res[e.index()] = Res::Builtin(b);
                        self.args(e, &[], &args, "method");
                        return match b {
                            Builtin::Len => p.usize_,
                            Builtin::IsEmpty => p.bool_,
                            _ => p.bytes_ref,
                        };
                    }
                }
                _ => {}
            }
            // the traits' methods, after the inherent ones
            let mut cands = self.trait_cands(st, mc.name);
            // (a `self: Box<Self>` method only at a `Box<X>` step, above)
            cands.retain(|c| !matches!(self.s.traits[c.0 as usize].items[c.1 as usize].self_kind, SelfKind::None | SelfKind::Boxed));
            // G151: an unsized receiver takes no by-value `self` (rustc's
            // implicit `Self: Sized`): `line[4..].into()` is `Into for &str`'s,
            // by the autoref below, not the blanket `Into for T` with T = str
            let unsized_st = self.unsized_ty(st);
            if unsized_st {
                cands.retain(|c| self.s.traits[c.0 as usize].items[c.1 as usize].self_kind != SelfKind::Value);
            }
            // rustc's order: by value, then `&`, then `&mut` (G116:
            // `(0..3).eq(it)` is Iterator's, not PartialEq's `&self`)
            if let Some(k) = cands.iter().map(|c| self.s.traits[c.0 as usize].items[c.1 as usize].self_kind as u8).min() {
                cands.retain(|c| self.s.traits[c.0 as usize].items[c.1 as usize].self_kind as u8 == k);
            }
            if cands.len() > 1 {
                let m = cat(&["multiple applicable items in scope: `", self.s.name(mc.name), "`"]);
                self.err(mc.name_sp, "E0034", m);
                for &a in args.iter() {
                    self.expr(a, None);
                }
                return self.err_ty();
            }
            if let Some((tr, idx, hint)) = cands.into_iter().next() {
                let it = &self.s.traits[tr as usize].items[idx as usize];
                let (decl, sk) = (it.decl, it.self_kind);
                return self.method_found(e, &mc, &args, i, st, decl, sk, Some((tr, idx, hint)), None);
            }
            // G90: then autoref'd, `&X` and `&mut X`: a by-value `self` of
            // an impl for a reference (`impl Mul for &M`: `a.mul(&b)`) that
            // holds (not std's `Iterator for &mut I` of a non-iterator)
            for (m, ar) in [(Mutbl::Not, 1u8), (Mutbl::Mut, 2)] {
                if self.inf.has_vars(&self.s.tcx, st) {
                    break;
                }
                let rt = self.mk(TyKind::Ref(m, st));
                let mut cands = self.trait_cands(rt, mc.name);
                // (G151: at an unsized type, a generic trait's (`Into<U>`, U
                // not yet known) as trait_cands kept it: select can't bind U)
                cands.retain(|c| self.s.traits[c.0 as usize].items[c.1 as usize].self_kind == SelfKind::Value && (unsized_st && self.s.traits[c.0 as usize].generics > 0 || self.s.select(rt, c.0, &[], &self.env, self.copy).is_some()));
                if let [(tr, idx, _)] = cands[..] {
                    let decl = self.s.traits[tr as usize].items[idx as usize].decl;
                    let hint = cands.pop().and_then(|c| c.2);
                    return self.method_found(e, &mc, &args, i, rt, decl, SelfKind::Value, Some((tr, idx, hint)), Some(ar));
                }
            }
        }
        // an array's last step: `[T]`, unsized behind the autoref (rustc's)
        if let Some(&last) = steps.last() {
            if let Some(TyKind::Array(el, _)) = self.kind_of(last) {
                let sl = self.mk(TyKind::Slice(el));
                let cands: Vec<_> = self.trait_cands(sl, mc.name).into_iter().filter(|c| !matches!(self.s.traits[c.0 as usize].items[c.1 as usize].self_kind, SelfKind::Value | SelfKind::Boxed)).collect();
                if cands.len() == 1 {
                    let (tr, idx, hint) = cands.into_iter().next().unwrap();
                    let it = &self.s.traits[tr as usize].items[idx as usize];
                    let (decl, sk) = (it.decl, it.self_kind);
                    let r = self.method_found(e, &mc, &args, steps.len() - 1, sl, decl, sk, Some((tr, idx, hint)), None);
                    self.t.adj[mc.recv.index()].unsize = true;
                    return r;
                }
            }
        }
        for &a in args.iter() {
            self.expr(a, None);
        }
        let rs = self.sh(rt);
        if !is_var(rs) || self.s.errors == self.errors0 {
            let m = cat(&["no method named `", self.s.name(mc.name), "` found for `", &self.tys(rt), "` in the current scope"]);
            let unknown = matches!(self.inf.var_kind(rs), Some(VarKind::Gen) | Some(VarKind::Diverging));
            self.err(mc.name_sp, if unknown { "E0282" } else { "E0599" }, m);
        }
        self.err_ty()
    }

    /// G105: whether inherent item `d`'s impl self type may be `st`
    /// (`impl W<&T>` beside `impl W<&mut T>`): the impl's parameters, and
    /// inference variables, match anything.
    fn def_fits(&self, d: Def, st: TyId) -> bool {
        let is = match d {
            Def::Fn(f) => self.s.fninfo[f.0 as usize].self_ty,
            Def::Const(c) => self.s.consts[c.0 as usize].self_ty,
            _ => None,
        };
        is.is_none_or(|is| self.fits(is, st))
    }

    fn fits(&self, a: TyId, b: TyId) -> bool {
        let b = self.inf.shallow(b);
        if is_var(b) || a == b {
            return true;
        }
        match (self.s.tcx.kind(a), self.s.tcx.kind(b)) {
            (TyKind::Param(_), _) => true,
            (TyKind::Adt(x, xs), TyKind::Adt(y, ys)) if x == y => xs.iter().zip(ys.iter()).all(|(&p, &q)| self.fits(p, q)),
            (TyKind::Tuple(xs), TyKind::Tuple(ys)) => xs.len() == ys.len() && xs.iter().zip(ys.iter()).all(|(&p, &q)| self.fits(p, q)),
            (TyKind::Ref(m, x), TyKind::Ref(n, y)) | (TyKind::RawPtr(m, x), TyKind::RawPtr(n, y)) => m == n && self.fits(*x, *y),
            (TyKind::Slice(x), TyKind::Slice(y)) => self.fits(*x, *y),
            (TyKind::Array(x, k), TyKind::Array(y, j)) => k == j && self.fits(*x, *y),
            _ => false,
        }
    }

    /// A method `f` (inherent, or trait item `tr` declared by `f`) found
    /// at autoderef step `i`, its Self `st`; `autoref` overrides the one
    /// its `self` asks for (Some(0): the step's value is the receiver).
    #[allow(clippy::too_many_arguments)]
    fn method_found(&mut self, e: ExprId, mc: &ast::MethodCall, args: &[ExprId], i: usize, st: TyId, f: FnId, sk: SelfKind, tr: Option<(u32, u32, Option<Vec<TyId>>)>, autoref: Option<u8>) -> TyId {
        if sk == SelfKind::None {
            let m = cat(&["no method named `", self.s.name(mc.name), "` found: `", self.s.name(mc.name), "` is an associated function, not a method"]);
            self.err(mc.name_sp, "E0599", m);
            for &a in args.iter() {
                self.expr(a, None);
            }
            return self.err_ty();
        }
        if let Some((t, _, _)) = &tr {
            if *t == self.s.drop_trait {
                self.err(mc.name_sp, "E0040", String::from("explicit use of destructor method"));
            }
        }
        let autoref = autoref.unwrap_or(match sk {
            SelfKind::Ref => 1,
            SelfKind::RefMut => 3,
            _ => 0,
        });
        self.t.adj[mc.recv.index()] = Adjust { derefs: i as u8, autoref, ..Adjust::default() };
        if autoref >= 2 {
            self.mark_mut(mc.recv);
        }
        self.t.res[e.index()] = Res::Method(f);
        let g = self.s.tcx.func(f).generics;
        let pg = self.s.fninfo[f.0 as usize].parent_generics;
        let mut targs = Vec::new();
        if let Some((t, idx, hint)) = tr {
            let (_, a) = self.trait_item_args(t, idx, st, hint);
            targs = a;
        } else if g > 0 {
            targs = (0..g).map(|_| self.inf.new_var(VarKind::Gen)).collect();
            if let Some(is) = self.s.fninfo[f.0 as usize].self_ty {
                let is = self.s.tcx.subst(is, &targs);
                self.unify(is, st);
            }
        }
        if let Some(ga) = mc.args_generic {
            // (not the parameters its bounds' associated types added, as
            // fn_type_args)
            let hidden = self.s.hidden.iter().find(|x| x.0 == f).map_or(0, |x| x.1);
            if g > pg + hidden {
                if let Some(own) = self.angle_types(ga, (g - pg - hidden) as usize, mc.name_sp) {
                    for (j, t) in own.into_iter().enumerate() {
                        self.unify(targs[pg as usize + j], t);
                    }
                }
            } else {
                let m = String::from("method takes 0 generic arguments but some were supplied");
                self.err(mc.name_sp, "E0107", m);
            }
        }
        let (ps, r) = self.sig_of(f, &targs);
        if !targs.is_empty() {
            let sp = self.ast[e].sp;
            self.push_obligations(sp, f, &targs);
            self.t.margs.push((e.index() as u32, targs));
        }
        self.args(e, &ps[1..], args, "method");
        // a projection's value (`it.next()`'s `Option<Item>`), as rustc's
        // normalized signature (G26)
        self.settle(r);
        r
    }

    fn field(&mut self, e: ExprId, base: ExprId, m: Member) -> TyId {
        let bt = self.expr(base, None);
        // as a method's receiver (`Deref::deref(&w).x`)
        if self.inf.has_vars(&self.s.tcx, bt) && !self.obligs.is_empty() {
            self.select_pending();
        }
        let steps = self.autoderef(bt);
        for (i, &st) in steps.iter().enumerate() {
            let found = match (self.kind_of(st), m) {
                (Some(TyKind::Tuple(ts)), Member::Index(n)) if (n as usize) < ts.len() => Some((n, ts[n as usize])),
                (Some(TyKind::Adt(a, args)), _) if self.s.tcx.adt(a).kind != AdtKind::Enum => {
                    // G176: a union's, read in `unsafe` (written anywhere)
                    if self.s.tcx.adt(a).kind == AdtKind::Union && self.unsafe_depth == 0 && self.assign_lhs != Some(e) {
                        self.err(self.ast[e].sp, "E0133", String::from("access to union field is unsafe and requires unsafe function or block"));
                    }
                    let fields = &self.s.tcx.adt(a).variants[0].fields;
                    let idx = match m {
                        Member::Named(n) => fields.iter().position(|f| f.name == Some(n)),
                        Member::Index(n) => Some(n as usize).filter(|&n| n < fields.len() && fields[n].name.is_none()),
                    };
                    idx.map(|i| (i as u32, self.s.tcx.field_ty(a, &args, 0, i as u32)))
                }
                _ => None,
            };
            if let Some((idx, ft)) = found {
                self.t.adj[base.index()] = Adjust { derefs: i as u8, ..Adjust::default() };
                self.t.res[e.index()] = Res::Field(idx);
                return ft;
            }
        }
        let name = match m {
            Member::Named(n) => String::from(self.s.name(n)),
            Member::Index(n) => num(n as u64),
        };
        let msg = cat(&["no field `", &name, "` on type `", &self.tys(bt), "`"]);
        self.err(self.ast[e].sp, if is_var(self.sh(bt)) { "E0282" } else { "E0609" }, msg);
        self.err_ty()
    }

    fn index(&mut self, e: ExprId, base: ExprId, idx: ExprId) -> TyId {
        let bt = self.expr(base, None);
        let steps = self.autoderef(bt);
        let p = self.s.p;
        let range = matches!(self.ast[self.peel(idx)].kind, ExprKind::Range(..));
        for (i, &st) in steps.iter().enumerate() {
            let k = self.kind_of(st);
            let (el, is_str) = match k {
                Some(TyKind::Array(el, _)) | Some(TyKind::Slice(el)) => (el, false),
                Some(TyKind::Str) => (p.str_, true),
                // `Index<Idx>`: `*Index::index(&base, idx)`
                // (a range: the built-in slicing, after a deref)
                Some(TyKind::Adt(..) | TyKind::Param(_)) if !range && self.s.ops_traits[2].is_some_and(|t| self.has_impl_of(t, st)) => {
                    self.t.adj[base.index()] = Adjust { derefs: i as u8, ..Adjust::default() };
                    // the one impl's Idx (E0308 against it, as rustc), else by
                    // the index's type
                    if let Some(ta) = self.ops_args(st, 2, &[]) {
                        self.expr_coerce(idx, ta[0]);
                        return ta[1];
                    }
                    let it = self.expr(idx, None);
                    if let Some(out) = self.overloaded(st, 2, &[it]) {
                        return out;
                    }
                    let m = cat(&["the type `", &self.tys(st), "` cannot be indexed by `", &self.tys(it), "`"]);
                    self.err(self.ast[e].sp, "E0277", m);
                    return self.err_ty();
                }
                _ => continue,
            };
            self.t.adj[base.index()] = Adjust { derefs: i as u8, ..Adjust::default() };
            if range {
                let r = self.peel(idx);
                if let ExprKind::Range(a, b, _) = self.ast[r].kind {
                    if let Some(a) = a {
                        self.expr_coerce(a, p.usize_);
                    }
                    if let Some(b) = b {
                        self.expr_coerce(b, p.usize_);
                    }
                }
                self.t.ty[r.index()] = p.unit;
                if idx != r {
                    self.t.ty[idx.index()] = p.unit;
                }
                return if is_str { p.str_ } else { self.mk(TyKind::Slice(el)) };
            }
            if is_str {
                let m = String::from("the type `str` cannot be indexed by an integer");
                self.err(self.ast[e].sp, "E0277", m);
                return self.err_ty();
            }
            self.expr_coerce(idx, p.usize_);
            return el;
        }
        self.expr(idx, None);
        let m = cat(&["cannot index into a value of type `", &self.tys(bt), "`"]);
        self.err(self.ast[e].sp, if is_var(self.sh(bt)) { "E0282" } else { "E0608" }, m);
        self.err_ty()
    }

    /// G155: `x?`'s value, the Ok (Some) type: still unknown (`Err("zero")?;`
    /// as a statement), it is a diverging one, falling back to `()`, as
    /// rustc's desugaring's `return` arm makes it.
    fn try_ok(&mut self, t: TyId) -> TyId {
        if super::infer::is_var(self.inf.shallow(t)) && self.inf.var_kind(self.inf.shallow(t)) == Some(VarKind::Gen) {
            let d = self.inf.new_var(VarKind::Diverging);
            self.unify(t, d);
        }
        t
    }

    fn try_expr(&mut self, e: ExprId, x: ExprId) -> TyId {
        let t = self.expr(x, None);
        let lang = self.s.tcx.lang;
        let sp = self.ast[e].sp;
        match self.kind_of(t) {
            Some(TyKind::Adt(a, args)) if Some(a) == lang.option => {
                let v = self.inf.new_var(VarKind::Gen);
                let want = self.mk(TyKind::Adt(a, alloc::vec![v]));
                let ret = self.ret;
                if !self.unify(ret, want) {
                    let m = cat(&["the `?` operator can only be used on `Option`s in a function that returns `Option`, not `", &self.tys(ret), "`"]);
                    self.err(sp, "E0277", m);
                }
                self.try_ok(args[0])
            }
            Some(TyKind::Adt(a, args)) if Some(a) == lang.result => {
                let (v, f) = (self.inf.new_var(VarKind::Gen), self.inf.new_var(VarKind::Gen));
                let want = self.mk(TyKind::Adt(a, alloc::vec![v, f]));
                let ret = self.ret;
                if !self.unify(ret, want) {
                    let m = cat(&["the `?` operator can only be used on `Result`s in a function that returns `Result`, not `", &self.tys(ret), "`"]);
                    self.err(sp, "E0277", m);
                } else if super::infer::is_var(self.inf.shallow(args[1])) {
                    self.try_errs.push((sp, f, args[1]));
                } else {
                    self.try_err(sp, f, args[1]);
                }
                self.try_ok(args[0])
            }
            _ => {
                let m = cat(&["the `?` operator can only be applied to values of type `Option` or `Result`, not `", &self.tys(t), "`"]);
                self.err(sp, "E0277", m);
                self.err_ty()
            }
        }
    }

    /// `?`'s error conversion: the same type, or `From::from(e)` (the
    /// builder's), an obligation.
    fn try_err(&mut self, sp: Sp, f: TyId, x: TyId) {
        if !self.unify(f, x) {
            if let Some(tr) = self.s.from_trait {
                self.obligs.push((sp, f, tr, alloc::vec![x]));
            }
        }
    }

    fn struct_lit(&mut self, e: ExprId, path: ast::PathId, fields: ast::List<ast::FieldInit>, base: Option<ExprId>) -> TyId {
        let sp = self.ast[e].sp;
        let d = self.s.resolve_path(self.ast, path, self.scope, Ns::Type, self.self_ty, self.file, true);
        let (a, v) = match d {
            Some(Def::Adt(a)) if self.s.tcx.adt(a).kind != AdtKind::Enum => (a, 0),
            Some(Def::Variant(a, v)) => (a, v),
            Some(_) => {
                self.err(sp, "E0574", String::from("expected struct, variant or union type"));
                return self.err_ty();
            }
            None => {
                for f in self.ast.list(fields).to_vec() {
                    self.expr(f.expr, None);
                }
                return self.err_ty();
            }
        };
        self.t.res[e.index()] = Res::Ctor(a, v);
        let (t, args) = self.adt_new(sp, a);
        // G117: `P::<Vec<u8>> { .. }`'s written arguments (G6's hidden ones
        // follow from them)
        let n = self.s.adtinfo[a.0 as usize].params as usize;
        for (x, y) in self.path_type_args(path, n).unwrap_or_default().into_iter().zip(args.clone()) {
            self.unify(x, y);
        }
        let nf = self.s.tcx.adt(a).variants[v as usize].fields.len();
        let mut seen = alloc::vec![false; nf];
        for f in self.ast.list(fields).to_vec() {
            let fields_def = &self.s.tcx.adt(a).variants[v as usize].fields;
            let idx = match f.name {
                Member::Named(n) => fields_def.iter().position(|x| x.name == Some(n)),
                Member::Index(n) => Some(n as usize).filter(|&n| n < nf),
            };
            let Some(idx) = idx else {
                let name = match f.name {
                    Member::Named(n) => String::from(self.s.name(n)),
                    Member::Index(n) => num(n as u64),
                };
                let m = cat(&["struct `", self.s.name(self.s.tcx.adt(a).name), "` has no field named `", &name, "`"]);
                self.err(f.sp, "E0560", m);
                self.expr(f.expr, None);
                continue;
            };
            if seen[idx] {
                self.err(f.sp, "E0062", String::from("field specified more than once"));
            }
            seen[idx] = true;
            let ft = self.s.tcx.field_ty(a, &args, v, idx as u32);
            self.expr_coerce(f.expr, ft);
        }
        let union = self.s.tcx.adt(a).kind == AdtKind::Union;
        match base {
            // G176: a union's literal has exactly one field
            _ if union => {
                if base.is_some() || seen.iter().filter(|&&s| s).count() != 1 {
                    self.err(sp, "E0784", String::from("union expressions should have exactly one field"));
                }
            }
            Some(b) => {
                self.expr_coerce(b, t);
            }
            None => {
                if seen.iter().any(|s| !s) {
                    let mut missing = String::new();
                    for (i, s) in seen.iter().enumerate() {
                        if !s {
                            if !missing.is_empty() {
                                missing.push_str(", ");
                            }
                            missing.push('`');
                            if let Some(n) = self.s.tcx.adt(a).variants[v as usize].fields[i].name {
                                missing.push_str(self.s.name(n));
                            }
                            missing.push('`');
                        }
                    }
                    self.err(sp, "E0063", cat(&["missing fields ", &missing, " in initializer"]));
                }
            }
        }
        t
    }

    // ------------------------------------------------------------ blocks, statements

    /// `coerce`: the tail is coerced to `exp` (which must then be Some).
    fn block(&mut self, b: BlockId, exp: Option<TyId>, coerce: bool) -> TyId {
        let u = (self.ast[b].kind == ast::BlockKind::Unsafe) as u32;
        self.unsafe_depth += u;
        let t = self.block_in(b, exp, coerce);
        self.unsafe_depth -= u;
        t
    }

    fn block_in(&mut self, b: BlockId, exp: Option<TyId>, coerce: bool) -> TyId {
        let blk = self.ast[b];
        let p = self.s.p;
        if blk.kind == ast::BlockKind::Async {
            self.s.unsupported(self.file, blk.sp, "an `async` block");
        }
        let mark = self.locals.len();
        let scope0 = self.scope;
        let stmts: Vec<ast::StmtId> = self.ast.list(blk.stmts).to_vec();
        // the block's items first: they are visible in the whole block
        let mut items = Vec::new();
        for &s in stmts.iter() {
            if let StmtKind::Item(it) = self.ast[s].kind {
                items.push(it);
            }
        }
        if !items.is_empty() {
            let prefix = self.prefix.clone();
            self.scope = self.s.collect_block_items(self.ast, &items, scope0, &prefix, self.file);
        }
        let mut diverges = false;
        for &s in stmts.iter() {
            let st = self.ast[s];
            match st.kind {
                StmtKind::Let(pat, ty, init, els) => {
                    let declared = ty.map(|t| self.s.resolve_ty(self.ast, t, self.scope, self.self_ty, self.file, Some(&mut self.inf)));
                    let t = match (declared, init) {
                        (Some(d), Some(i)) => {
                            let it = self.expr_coerce(i, d);
                            if it == p.never {
                                diverges = true;
                            }
                            d
                        }
                        (None, Some(i)) => {
                            let it = self.expr(i, None);
                            if it == p.never {
                                diverges = true;
                            }
                            it
                        }
                        (Some(d), None) => d,
                        (None, None) => self.inf.new_var(VarKind::Gen),
                    };
                    if let Some(eb) = els {
                        let et = self.block(eb, None, false);
                        if et != p.never {
                            self.err(self.ast[eb].sp, "E0308", String::from("`else` clause of `let...else` does not diverge"));
                        }
                    }
                    self.pat_top(pat, t, els.is_some());
                    if let Some(i) = init {
                        self.ref_mut_on(pat, i);
                    }
                    if init.is_none() && els.is_some() {
                        self.err(st.sp, "", String::from("`let...else` needs an initializer"));
                    }
                }
                StmtKind::Item(_) | StmtKind::Empty | StmtKind::Err => {}
                StmtKind::Expr(x) => {
                    let t = self.expr_coerce(x, p.unit);
                    if t == p.never || self.t.ty[x.index()] == p.never {
                        diverges = true;
                    }
                }
                StmtKind::Semi(x) => {
                    let t = self.expr(x, None);
                    if t == p.never {
                        diverges = true;
                    }
                }
            }
        }
        let t = match blk.tail {
            Some(x) => {
                let t = match (coerce, exp) {
                    (true, Some(target)) => {
                        let t = self.expr_coerce(x, target);
                        if self.t.ty[x.index()] == p.never { p.never } else { t }
                    }
                    _ => self.expr(x, exp),
                };
                if diverges && t != p.never {
                    // still the tail's type; the code after a return is dead
                }
                t
            }
            None => {
                if diverges {
                    p.never
                } else {
                    if coerce {
                        if let Some(target) = exp {
                            if !self.unify(target, p.unit) {
                                let sp = Sp { lo: blk.sp.hi.saturating_sub(1), hi: blk.sp.hi };
                                let m = cat(&["mismatched types: expected `", &self.tys(target), "`, found `()`"]);
                                self.err(sp, "E0308", m);
                            }
                        }
                    }
                    p.unit
                }
            }
        };
        self.truncate_locals(mark);
        self.scope = scope0;
        t
    }

    /// A `ref mut` binding of `pat` (not under a `&` pattern) borrows
    /// place `scrut` mutably: `let (ref mut a, _) = **v` is `deref_mut`.
    fn ref_mut_on(&mut self, pat: PatId, scrut: ExprId) {
        fn has(ast: &Ast, p: PatId) -> bool {
            match ast[p].kind {
                PatKind::Ident { by_ref, mutbl, sub, .. } => by_ref && mutbl == ast::Mutability::Mut || sub.is_some_and(|x| has(ast, x)),
                PatKind::TupleStruct(_, l) | PatKind::Tuple(l) | PatKind::Slice(l) | PatKind::Or(l) => ast.list(l).iter().any(|&x| has(ast, x)),
                PatKind::Struct(_, fs, _) => ast.list(fs).iter().any(|f| has(ast, f.pat)),
                PatKind::Paren(x) => has(ast, x),
                _ => false,
            }
        }
        if has(self.ast, pat) && is_place(self.ast, scrut) {
            self.mark_mut(scrut);
        }
    }

    /// An `if`/`while` condition: a bool, or `let` (chains with `&&`).
    fn cond(&mut self, c: ExprId) {
        let p = self.s.p;
        match self.ast[c].kind {
            ExprKind::Let(pat, scrut) => {
                let t = self.expr(scrut, None);
                self.pat_top(pat, t, true);
                self.ref_mut_on(pat, scrut);
                self.t.ty[c.index()] = p.bool_;
            }
            ExprKind::Binary(AB::And, a, b) if self.has_let(c) => {
                self.cond(a);
                self.cond(b);
                self.t.ty[c.index()] = p.bool_;
            }
            ExprKind::Paren(x) if self.has_let(x) => {
                self.cond(x);
                self.t.ty[c.index()] = p.bool_;
            }
            _ => {
                self.expr_coerce(c, p.bool_);
            }
        }
    }

    pub fn has_let(&self, c: ExprId) -> bool {
        match self.ast[c].kind {
            ExprKind::Let(..) => true,
            ExprKind::Binary(AB::And, a, b) => self.has_let(a) || self.has_let(b),
            ExprKind::Paren(x) => self.has_let(x),
            _ => false,
        }
    }

    fn match_expr(&mut self, _e: ExprId, scrut: ExprId, arms: ast::List<ast::Arm>, exp: Option<TyId>, coerce: bool) -> TyId {
        let p = self.s.p;
        let st = self.expr(scrut, None);
        let arms: Vec<ast::Arm> = self.ast.list(arms).to_vec();
        let target = if coerce { exp } else { None };
        let mut result: Option<TyId> = None;
        let mut all_never = true;
        let mut bodies = Vec::new();
        for arm in arms.iter() {
            let mark = self.locals.len();
            self.pat_top(arm.pat, st, true);
            self.ref_mut_on(arm.pat, scrut);
            if let Some(g) = arm.guard {
                self.cond(g);
            }
            let t = match target {
                Some(tt) => {
                    let t = self.expr_coerce(arm.body, tt);
                    if self.t.ty[arm.body.index()] == p.never { p.never } else { t }
                }
                None => self.expr(arm.body, result.or(exp)),
            };
            self.truncate_locals(mark);
            if t == p.never {
                continue;
            }
            all_never = false;
            bodies.push(arm.body);
            match result {
                None => result = Some(t),
                Some(r) => {
                    // G80: two fn items or closures, at a fn pointer
                    if let Some(fp) = self.fn_lub(r, t).filter(|_| target.is_none()) {
                        for &y in bodies.iter() {
                            let ty = self.t.ty[y.index()];
                            self.coerce(y, ty, fp);
                        }
                        result = Some(fp);
                    } else if target.is_none() && !self.unify(r, t) {
                        let m = cat(&["`match` arms have incompatible types: expected `", &self.tys(r), "`, found `", &self.tys(t), "`"]);
                        self.err(self.ast[arm.body].sp, "E0308", m);
                    }
                }
            }
        }
        if all_never {
            return p.never;
        }
        target.or(result).unwrap_or(p.unit)
    }

    // ------------------------------------------------------------ patterns

    /// A top-level pattern: checks it against `t` and brings its bindings
    /// into scope. `refutable`: whether refutable patterns are allowed
    /// (`match`, `if let`; not plain `let`, which builds them anyway).
    pub fn pat_top(&mut self, p: PatId, t: TyId, refutable: bool) {
        let mut binds: Vec<(Sym, VarId)> = Vec::new();
        self.pat(p, t, None, &mut binds, false);
        let _ = refutable;
        for (n, v) in binds {
            self.push_local(n, v);
        }
    }

    /// `[a, b, rest @ .., z]` against an array or a slice.
    fn slice_pat(&mut self, sp: Sp, pats: &[PatId], t: TyId, bm: Option<Mutbl>, binds: &mut Vec<(Sym, VarId)>, in_or: bool) {
        let (el, len) = match self.kind_of(t) {
            // (plan 3.9: drop elaboration would unroll over N; rustc: E0730)
            Some(TyKind::Array(..)) if self.kind_of(t).is_some_and(|k| matches!(k, TyKind::Array(_, n) if n >= crate::ty::LENP)) => {
                self.s.unsupported(self.file, sp, "an array pattern on a const generic length");
                for &x in pats {
                    let et = self.err_ty();
                    self.pat(x, et, bm, binds, in_or);
                }
                return;
            }
            Some(TyKind::Array(el, n)) => (el, Some(n)),
            Some(TyKind::Slice(el)) => (el, None),
            _ => {
                let m = cat(&["expected an array or slice, found `", &self.tys(t), "`"]);
                self.err(sp, "E0529", m);
                for &x in pats {
                    let et = self.err_ty();
                    self.pat(x, et, bm, binds, in_or);
                }
                return;
            }
        };
        let rest = pats.iter().position(|&x| is_rest_pat(self.ast, x));
        let fixed = pats.len() - rest.is_some() as usize;
        if let Some(n) = len {
            if rest.is_none() && fixed as u64 != n as u64 {
                let m = cat(&["pattern requires ", &crate::sema::num(fixed as u64), " elements but array has ", &crate::sema::num(n as u64)]);
                self.err(sp, "E0527", m);
            } else if rest.is_some() && fixed as u64 > n as u64 {
                let m = cat(&["pattern requires at least ", &crate::sema::num(fixed as u64), " elements but array has ", &crate::sema::num(n as u64)]);
                self.err(sp, "E0528", m);
            }
        }
        for (i, &x) in pats.iter().enumerate() {
            if Some(i) != rest {
                self.pat(x, el, bm, binds, in_or);
                continue;
            }
            // `..` itself, or `name @ ..`: the subslice in between
            if let PatKind::Ident { .. } = self.ast[x].kind {
                // the rest is a `Proj::Subslice` place: `[T; n - k]` of an
                // array, `[T]` of a slice (only borrowed)
                let st = match len {
                    Some(n) => self.mk(TyKind::Array(el, n.saturating_sub(fixed as _))),
                    None => {
                        if bm.is_none() {
                            let m = cat(&["the size for values of type `[", &self.tys(el), "]` cannot be known at compilation time"]);
                            self.err(self.ast[x].sp, "E0277", m);
                        }
                        self.mk(TyKind::Slice(el))
                    }
                };
                self.pat(x, st, bm, binds, in_or);
            }
        }
    }

    fn pat(&mut self, p: PatId, expected: TyId, bm: Option<Mutbl>, binds: &mut Vec<(Sym, VarId)>, in_or: bool) {
        let pt = self.ast[p];
        let sp = pt.sp;
        // match ergonomics: peel references off the scrutinee for
        // non-reference patterns
        let is_refpat = matches!(pt.kind, PatKind::Ref(..));
        let peels = match pt.kind {
            PatKind::Wild | PatKind::Rest | PatKind::Paren(_) | PatKind::Or(_) => false,
            PatKind::Ident { name, sub: None, by_ref: false, mutbl: ast::Mutability::Not } => self.ident_is_ctor(name).is_some(),
            PatKind::Ident { .. } => false,
            // G146: a byte string's type is a reference, so (rustc's
            // AdjustMode::Pass for a literal of reference type) the
            // scrutinee isn't peeled for one
            PatKind::Lit(e) => match self.ast[e].kind {
                ExprKind::Lit(ast::Lit { kind: LitKind::ByteStr, .. }) => false,
                ExprKind::Lit(ast::Lit { kind: LitKind::Str, .. }) => self.str_lit_needs_peel(expected),
                _ => true,
            },
            _ => !is_refpat,
        };
        let mut t = expected;
        let mut bm = bm;
        if peels {
            let mut n = 0u8;
            loop {
                match self.kind_of(t) {
                    Some(TyKind::Ref(m, x)) => {
                        // a str literal pattern stops at &str
                        if let PatKind::Lit(_) = pt.kind {
                            if matches!(self.kind_of(x), Some(TyKind::Str)) {
                                break;
                            }
                        }
                        n += 1;
                        t = x;
                        bm = Some(match (bm, m) {
                            (Some(Mutbl::Not), _) | (_, Mutbl::Not) => Mutbl::Not,
                            _ => Mutbl::Mut,
                        });
                    }
                    _ => break,
                }
            }
            self.t.pat_derefs[p.index()] = n;
        }
        self.t.pat_ty[p.index()] = t;
        match pt.kind {
            PatKind::Wild | PatKind::Rest => {}
            PatKind::Paren(x) => self.pat(x, t, bm, binds, in_or),
            PatKind::Ident { by_ref, mutbl: m, name, sub } => {
                if sub.is_none() && !by_ref && m == ast::Mutability::Not {
                    if let Some(d) = self.ident_is_ctor(name) {
                        self.pat_path_def(p, d, t);
                        return;
                    }
                }
                let mutable = !by_ref && m == ast::Mutability::Mut;
                // under a by-reference default binding mode, `mut x` resets
                // it to by-value (a move or copy out of the place); 2024
                // rejects that and an explicit `ref` there
                if bm.is_some() && (mutable || by_ref) && self.s.opts.edition != crate::syntax::Edition::E2021 {
                    self.err(sp, "", String::from("binding modifier `mut` or `ref` within an implicitly-borrowing pattern"));
                }
                let (vty, by) = if by_ref {
                    let mm = if m == ast::Mutability::Mut { Mutbl::Mut } else { Mutbl::Not };
                    (self.mk(TyKind::Ref(mm, t)), Some(mm))
                } else {
                    match bm {
                        Some(mm) if !mutable => (self.mk(TyKind::Ref(mm, t)), Some(mm)),
                        _ => (t, None),
                    }
                };
                let v = if in_or {
                    match binds.iter().find(|(n, _)| *n == name) {
                        Some(&(_, v)) => {
                            let vt = self.t.vars[v as usize].ty;
                            if !self.unify(vt, vty) {
                                self.mismatch(sp, vt, vty);
                            }
                            v
                        }
                        None => {
                            let v = self.new_var(name, vty, mutable, sp, by);
                            binds.push((name, v));
                            v
                        }
                    }
                } else {
                    if binds.iter().any(|(n, _)| *n == name) {
                        let m = cat(&["identifier `", self.s.name(name), "` is bound more than once in the same pattern"]);
                        self.err(sp, "E0416", m);
                    }
                    let v = self.new_var(name, vty, mutable, sp, by);
                    binds.push((name, v));
                    v
                };
                self.t.pat_res[p.index()] = PRes::Binding(v);
                if let Some(s) = sub {
                    self.pat(s, t, bm, binds, in_or);
                }
            }
            PatKind::Lit(e) => {
                let lt = self.expr(e, Some(t));
                // G146: rustc's check_pat_lit: a byte string is a `&[u8]`
                // where the scrutinee is one (array patterns' rule), else
                // its own `&[u8; N]`
                if matches!(self.ast[e].kind, ExprKind::Lit(ast::Lit { kind: LitKind::ByteStr, .. })) {
                    if let Some(el) = self.slice_ref_elem(t) {
                        if !self.unify(el, self.s.p.u8_) {
                            self.mismatch(sp, t, lt);
                        }
                        return;
                    }
                }
                if !self.unify(lt, t) {
                    self.mismatch(sp, t, lt);
                }
            }
            PatKind::Range(a, b, _) => {
                for x in [a, b].into_iter().flatten() {
                    let xt = self.expr(x, Some(t));
                    if !self.unify(xt, t) {
                        self.mismatch(self.ast[x].sp, t, xt);
                    }
                }
                let ts = self.sh(t);
                let ok = self.inf.var_kind(ts).is_some() || matches!(self.kind_of(ts), Some(TyKind::Int(_) | TyKind::Char));
                if !ok {
                    self.err(sp, "E0029", String::from("only `char` and numeric types are allowed in range patterns"));
                }
            }
            PatKind::Path(path) => {
                let d = self.s.resolve_path(self.ast, path, self.scope, Ns::Value, self.self_ty, self.file, true);
                if let Some(d) = d {
                    self.pat_path_def(p, d, t);
                }
            }
            PatKind::TupleStruct(path, pats) => {
                let pats: Vec<PatId> = self.ast.list(pats).to_vec();
                let d = self.s.resolve_path(self.ast, path, self.scope, Ns::Value, self.self_ty, self.file, true);
                let Some(Def::Variant(a, v)) = d else {
                    if d.is_some() {
                        self.err(sp, "E0164", String::from("expected tuple struct or tuple variant"));
                    }
                    for &x in pats.iter() {
                        let et = self.err_ty();
                        self.pat(x, et, bm, binds, in_or);
                    }
                    return;
                };
                if self.s.adtinfo[a.0 as usize].ctors[v as usize] != CtorKind::Tuple {
                    self.err(sp, "E0532", String::from("expected tuple struct or tuple variant"));
                    return;
                }
                self.t.pat_res[p.index()] = PRes::Ctor(a, v);
                let (at, args) = self.adt_fresh(a);
                if !self.unify(at, t) {
                    self.mismatch(sp, t, at);
                    return;
                }
                let n = self.s.tcx.adt(a).variants[v as usize].fields.len();
                let ftys: Vec<TyId> = (0..n).map(|i| self.s.tcx.field_ty(a, &args, v, i as u32)).collect();
                self.subpats(sp, &pats, &ftys, bm, binds, in_or);
            }
            PatKind::Tuple(pats) => {
                let pats: Vec<PatId> = self.ast.list(pats).to_vec();
                let has_rest = pats.iter().any(|&x| matches!(self.ast[x].kind, PatKind::Rest));
                let ftys = match self.kind_of(t) {
                    Some(TyKind::Tuple(ts)) => ts,
                    _ if !has_rest => {
                        let ts: Vec<TyId> = pats.iter().map(|_| self.inf.new_var(VarKind::Gen)).collect();
                        let tt = self.mk(TyKind::Tuple(ts.clone()));
                        if !self.unify(tt, t) {
                            self.mismatch(sp, t, tt);
                            return;
                        }
                        ts
                    }
                    _ => {
                        let m = cat(&["mismatched types: expected `", &self.tys(t), "`, found a tuple"]);
                        self.err(sp, "E0308", m);
                        return;
                    }
                };
                self.subpats(sp, &pats, &ftys, bm, binds, in_or);
            }
            PatKind::Struct(path, fps, _rest) => {
                let d = self.s.resolve_path(self.ast, path, self.scope, Ns::Type, self.self_ty, self.file, true);
                let (a, v) = match d {
                    Some(Def::Adt(a)) if self.s.tcx.adt(a).kind == AdtKind::Struct => (a, 0),
                    Some(Def::Variant(a, v)) => (a, v),
                    // (G176: by design for now)
                    Some(Def::Adt(a)) if self.s.tcx.adt(a).kind == AdtKind::Union => {
                        self.s.unsupported(self.file, sp, "a pattern on a union");
                        return;
                    }
                    _ => {
                        if d.is_some() {
                            self.err(sp, "E0574", String::from("expected struct or variant"));
                        }
                        return;
                    }
                };
                self.t.pat_res[p.index()] = PRes::Ctor(a, v);
                let (at, args) = self.adt_fresh(a);
                if !self.unify(at, t) {
                    self.mismatch(sp, t, at);
                    return;
                }
                for fp in self.ast.list(fps).to_vec() {
                    let fields = &self.s.tcx.adt(a).variants[v as usize].fields;
                    let idx = match fp.name {
                        Member::Named(n) => fields.iter().position(|f| f.name == Some(n)),
                        Member::Index(n) => Some(n as usize).filter(|&n| n < fields.len()),
                    };
                    match idx {
                        Some(i) => {
                            let ft = self.s.tcx.field_ty(a, &args, v, i as u32);
                            self.pat(fp.pat, ft, bm, binds, in_or);
                        }
                        None => {
                            self.err(fp.sp, "E0026", String::from("variant does not have a field with this name"));
                        }
                    }
                }
            }
            PatKind::Ref(_, x) => match self.kind_of(t) {
                Some(TyKind::Ref(_, inner)) => self.pat(x, inner, None, binds, in_or),
                _ => {
                    let m = cat(&["mismatched types: expected `", &self.tys(t), "`, found a reference"]);
                    self.err(sp, "E0308", m);
                }
            },
            PatKind::Or(alts) => {
                let alts: Vec<PatId> = self.ast.list(alts).to_vec();
                let before = binds.len();
                for (i, &x) in alts.iter().enumerate() {
                    self.pat(x, t, bm, binds, true);
                    if i == 0 && !in_or {
                        // later alternatives must bind the same names
                    }
                }
                let _ = before;
            }
            PatKind::Slice(pats) => {
                let pats: Vec<PatId> = self.ast.list(pats).to_vec();
                self.slice_pat(sp, &pats, t, bm, binds, in_or);
            }
            PatKind::Macro(_) => self.s.unsupported(self.file, sp, "a macro in a pattern"),
            PatKind::Err => {}
        }
    }

    /// `&[T]`'s T (G146: a byte string at a `&[_]` is a `&[u8]`).
    fn slice_ref_elem(&self, t: TyId) -> Option<TyId> {
        match self.kind_of(t) {
            Some(TyKind::Ref(_, x)) => match self.kind_of(x) {
                Some(TyKind::Slice(el)) => Some(el),
                _ => None,
            },
            _ => None,
        }
    }

    fn str_lit_needs_peel(&self, t: TyId) -> bool {
        // `&&str` against `"x"`: peel to `&str`
        match self.kind_of(t) {
            Some(TyKind::Ref(_, x)) => matches!(self.kind_of(x), Some(TyKind::Ref(..))),
            _ => false,
        }
    }

    /// Whether a lone identifier in a pattern names a unit struct, unit
    /// variant or const (then it is a path pattern, not a binding).
    fn ident_is_ctor(&self, name: Sym) -> Option<Def> {
        match self.s.lookup(self.scope, name, Ns::Value) {
            Some(d @ Def::Variant(a, v)) if self.s.adtinfo[a.0 as usize].ctors[v as usize] == CtorKind::Unit => Some(d),
            Some(d @ Def::Const(_)) => Some(d),
            _ => None,
        }
    }

    fn pat_path_def(&mut self, p: PatId, d: Def, t: TyId) {
        let sp = self.ast[p].sp;
        match d {
            Def::Variant(a, v) => {
                if self.s.adtinfo[a.0 as usize].ctors[v as usize] != CtorKind::Unit {
                    self.err(sp, "E0532", String::from("expected unit struct, unit variant or constant, found tuple variant"));
                    return;
                }
                self.t.pat_res[p.index()] = PRes::Ctor(a, v);
                let (at, _) = self.adt_fresh(a);
                if !self.unify(at, t) {
                    self.mismatch(sp, t, at);
                }
            }
            Def::Const(c) if self.s.consts[c.0 as usize].is_static => {
                self.err(sp, "E0530", String::from("match bindings cannot shadow statics"));
            }
            Def::Const(c) => {
                self.t.pat_res[p.index()] = PRes::Const(c);
                self.s.const_value(c);
                let ct = self.s.consts[c.0 as usize].ty;
                if !self.unify(ct, t) {
                    self.mismatch(sp, t, ct);
                }
            }
            _ => self.err(sp, "E0532", String::from("expected unit struct, unit variant or constant")),
        }
    }

    fn subpats(&mut self, sp: Sp, pats: &[PatId], ftys: &[TyId], bm: Option<Mutbl>, binds: &mut Vec<(Sym, VarId)>, in_or: bool) {
        let rest = pats.iter().position(|&x| matches!(self.ast[x].kind, PatKind::Rest));
        let n = ftys.len();
        match rest {
            None => {
                if pats.len() != n {
                    let m = cat(&["this pattern has ", &num(pats.len() as u64), " fields, but the corresponding type has ", &num(n as u64), " fields"]);
                    self.err(sp, "E0023", m);
                }
                for (i, &x) in pats.iter().enumerate() {
                    let ft = match ftys.get(i) {
                        Some(&f) => f,
                        None => self.err_ty(),
                    };
                    self.pat(x, ft, bm, binds, in_or);
                }
            }
            Some(r) => {
                let after = pats.len() - r - 1;
                if r + after > n {
                    self.err(sp, "E0023", String::from("this pattern has too many fields"));
                    return;
                }
                for (i, &x) in pats[..r].iter().enumerate() {
                    self.pat(x, ftys[i], bm, binds, in_or);
                }
                for (j, &x) in pats[r + 1..].iter().enumerate() {
                    self.pat(x, ftys[n - after + j], bm, binds, in_or);
                }
            }
        }
    }

    // ------------------------------------------------------------ macros

    fn macro_expr(&mut self, e: ExprId, m: ast::MacroId, exp: Option<TyId>) -> TyId {
        let mc = self.ast[m];
        let p = self.s.p;
        // `vec![a, b]`, `vec![x; n]`: a Vec<T> (std-lite's)
        if let (MacArgs::Exprs(_) | MacArgs::Repeat(..), Some(va)) = (mc.args, self.s.lang_vec) {
            let known = match exp.and_then(|t| self.kind_of(t)) {
                Some(TyKind::Adt(a, x)) if a == va => x.first().copied(),
                _ => None,
            };
            let mut el = known.unwrap_or_else(|| self.inf.new_var(VarKind::Gen));
            match mc.args {
                MacArgs::Exprs(l) => {
                    let xs = self.ast.list(l).to_vec();
                    el = self.elems(&xs, el, known.is_some());
                }
                MacArgs::Repeat(x, n) => {
                    self.expr_coerce(x, el);
                    self.expr_coerce(n, p.usize_);
                    // `vec![x; n]` clones x (std's `T: Clone`)
                    if let Some(tr) = self.s.clone_trait {
                        self.obligs.push((self.ast[x].sp, el, tr, Vec::new()));
                    }
                }
                _ => {}
            }
            return self.mk(TyKind::Adt(va, alloc::vec![el]));
        }
        let sp = mc.sp;
        let segs = self.ast.list(self.ast[mc.path].segs);
        let name = segs.last().map(|s| s.name).unwrap_or(sym::UNDERSCORE);
        let MacArgs::Format { pre, fmt, args } = mc.args else {
            if let MacArgs::Matches(x, pat, guard) = mc.args {
                let t = self.expr(x, None);
                let mark = self.locals.len();
                self.pat_top(pat, t, true);
                if let Some(g) = guard {
                    self.cond(g);
                }
                self.truncate_locals(mark);
                return p.bool_;
            }
            let what = cat(&["the macro `", self.s.name(name), "!`"]);
            self.s.unsupported(self.file, sp, &what);
            return self.err_ty();
        };
        let pre: Vec<ExprId> = self.ast.list(pre).to_vec();
        let n = self.s.sy.get(name).to_vec();
        match &n[..] {
            b"println" | b"print" | b"eprintln" | b"eprint" => {
                if let Some(f) = fmt {
                    self.fmt_plan(m, f, args);
                } else if n == b"print" || n == b"eprint" {
                    self.err(sp, "", String::from("requires at least a format string argument"));
                }
                p.unit
            }
            b"panic" | b"unreachable" | b"todo" | b"unimplemented" => {
                if let Some(f) = fmt {
                    self.fmt_plan(m, f, args);
                }
                p.never
            }
            b"format" => {
                match fmt {
                    Some(f) => self.fmt_plan(m, f, args),
                    None => self.err(sp, "", String::from("requires at least a format string argument")),
                }
                match self.s.lang_string {
                    Some(a) => self.mk(TyKind::Adt(a, Vec::new())),
                    None => self.err_ty(),
                }
            }
            b"write" | b"writeln" => {
                // `write!(f, ...)` on a `&mut fmt::Formatter` (a String or an
                // io::Write is M5)
                let Some(&dst) = pre.first() else {
                    self.err(sp, "", String::from("requires a destination and a format string"));
                    return self.err_ty();
                };
                let t = self.expr(dst, None);
                let r = self.write_dst(dst, t);
                if let Some(f) = fmt {
                    self.fmt_plan(m, f, args);
                } else if n == b"write" {
                    self.err(sp, "", String::from("requires at least a format string argument"));
                }
                r
            }
            b"assert" | b"debug_assert" => {
                if let Some(&c) = pre.first() {
                    self.expr_coerce(c, p.bool_);
                }
                if let Some(f) = fmt {
                    self.fmt_plan(m, f, args);
                }
                p.unit
            }
            b"assert_eq" | b"assert_ne" | b"debug_assert_eq" | b"debug_assert_ne" => {
                if pre.len() == 2 {
                    // `*left == *right` (PartialEq, a user impl's too)
                    let (ta, tb) = self.compare(sp, AB::Eq, pre[0], pre[1]);
                    self.need_fmt(self.ast[pre[0]].sp, ta, true);
                    if tb != ta {
                        self.need_fmt(self.ast[pre[1]].sp, tb, true);
                    }
                }
                if let Some(f) = fmt {
                    self.fmt_plan(m, f, args);
                }
                p.unit
            }
            _ => {
                let what = cat(&["the macro `", self.s.name(name), "!`"]);
                self.s.unsupported(self.file, sp, &what);
                for &x in pre.iter() {
                    self.expr(x, None);
                }
                let _ = e;
                self.err_ty()
            }
        }
    }

    /// Parses the format string, checks the arguments, and stores the plan.
    fn fmt_plan(&mut self, m: ast::MacroId, f: ExprId, args: ast::List<ast::FmtArg>) {
        let fsp = self.ast[f].sp;
        let text = self.s.lit_text(self.file, fsp).to_vec();
        let mut s = Vec::new();
        lit::str_value(&text, &mut s);
        self.t.ty[f.index()] = self.s.p.str_ref;
        let pieces = match sfmt::parse(&s) {
            Ok(p) => p,
            Err(msg) => {
                self.err(fsp, "", String::from(msg));
                return;
            }
        };
        let fargs: Vec<ast::FmtArg> = self.ast.list(args).to_vec();
        let mut plan = FmtPlan::default();
        for a in fargs.iter() {
            plan.args.push(FmtSrc::Expr(a.expr));
        }
        let mut used = alloc::vec![false; fargs.len()];
        let mut next = 0u32;
        let mut tys: Vec<Option<TyId>> = alloc::vec![None; fargs.len()];
        // resolve every reference to an argument index
        let resolve = |ck: &mut Ck, r: ArgRef, next: &mut u32, plan: &mut FmtPlan, used: &mut Vec<bool>| -> Option<u32> {
            let i = match r {
                ArgRef::Next => {
                    let i = *next;
                    *next += 1;
                    i
                }
                ArgRef::Index(i) => i,
                ArgRef::Name(lo, hi) => {
                    let name = ck.s.sy.intern(&s[lo as usize..hi as usize]);
                    if let Some(i) = fargs.iter().position(|a| a.name == Some(name)) {
                        i as u32
                    } else {
                        // an implicit capture: a local or a const
                        let src = match ck.lookup_local(name) {
                            Some(v) => Some(FmtSrc::Var(v)),
                            None => match ck.s.lookup(ck.scope, name, Ns::Value) {
                                Some(Def::Const(c)) => Some(FmtSrc::Const(c)),
                                _ => None,
                            },
                        };
                        match src {
                            Some(src) => {
                                if let Some(i) = plan.args.iter().position(|a| *a == src) {
                                    return Some(i as u32);
                                }
                                plan.args.push(src);
                                used.push(true);
                                return Some(plan.args.len() as u32 - 1);
                            }
                            None => {
                                let m = cat(&["cannot find value `", ck.s.name(name), "` in this scope"]);
                                ck.err(fsp, "E0425", m);
                                return None;
                            }
                        }
                    }
                }
            };
            if (i as usize) >= fargs.len() {
                let m = cat(&["invalid reference to positional argument ", &num(i as u64), " (there ", if fargs.len() == 1 { "is " } else { "are " }, &num(fargs.len() as u64), " argument", if fargs.len() == 1 { ")" } else { "s)" }]);
                ck.err(fsp, "", m);
                return None;
            }
            used[i as usize] = true;
            Some(i)
        };
        for pc in pieces {
            match pc {
                Piece::Lit(b) => plan.pieces.push(FPiece::Lit(b)),
                Piece::Arg(r, spec) => {
                    let width = match spec.width {
                        Count::Arg(w) => resolve(self, w, &mut next, &mut plan, &mut used),
                        _ => None,
                    };
                    let prec = match spec.prec {
                        Count::Arg(w) => resolve(self, w, &mut next, &mut plan, &mut used),
                        _ => None,
                    };
                    let Some(arg) = resolve(self, r, &mut next, &mut plan, &mut used) else { continue };
                    plan.pieces.push(FPiece::Arg { arg, spec, width, prec });
                }
            }
        }
        // check the argument expressions, in order
        for (i, a) in fargs.iter().enumerate() {
            tys[i] = Some(self.expr(a.expr, None));
            if !used[i] {
                self.err(self.ast[a.expr].sp, "", String::from(if a.name.is_some() { "named argument never used" } else { "argument never used" }));
            }
        }
        let p = self.s.p;
        for pc in plan.pieces.clone().iter() {
            if let FPiece::Arg { arg, spec, width, prec } = pc {
                for c in [width, prec].into_iter().flatten() {
                    if let FmtSrc::Expr(x) = plan.args[*c as usize] {
                        let t = self.t.ty[x.index()];
                        if !self.unify(t, p.usize_) {
                            self.mismatch(self.ast[x].sp, p.usize_, t);
                        }
                    }
                }
                let (t, asp) = match plan.args[*arg as usize] {
                    FmtSrc::Expr(x) => (self.t.ty[x.index()], self.ast[x].sp),
                    FmtSrc::Var(v) => (self.t.vars[v as usize].ty, fsp),
                    FmtSrc::Const(c) => (self.s.consts[c.0 as usize].ty, fsp),
                };
                self.settle(t);
                self.need_fmt(asp, t, spec.ty == b'?');
                if matches!(spec.ty, b'x' | b'X' | b'o' | b'b') && !self.is_int(t) {
                    let m = cat(&["the trait bound `", &self.tys(t), ": fmt::LowerHex` is not satisfied"]);
                    self.err(asp, "E0277", m);
                }
                if matches!(spec.ty, b'e' | b'E') && !self.is_num(t) {
                    let m = cat(&["the trait bound `", &self.tys(t), ": fmt::LowerExp` is not satisfied"]);
                    self.err(asp, "E0277", m);
                }
            }
        }
        self.t.fmts.push((m.index() as u32, plan));
    }

    fn is_int(&self, t: TyId) -> bool {
        let t = self.deref_all(t);
        self.inf.var_kind(t) == Some(VarKind::Int) || matches!(self.kind_of(t), Some(TyKind::Int(_)))
    }

    fn is_num(&self, t: TyId) -> bool {
        let t = self.deref_all(t);
        matches!(self.inf.var_kind(t), Some(VarKind::Int | VarKind::Float)) || matches!(self.kind_of(t), Some(TyKind::Int(_) | TyKind::Float(_)))
    }

    fn deref_all(&self, t: TyId) -> TyId {
        let mut t = self.sh(t);
        while let Some(TyKind::Ref(_, x)) = self.kind_of(t) {
            t = self.sh(x);
        }
        t
    }

    /// `write!`'s destination `dst` of type `t`, and the macro's type: a
    /// `&mut fmt::Formatter`, or a String (or `&mut` of one), `s` by its
    /// autoref `&mut s` (fmt::Result); else an io::Write W (or `&mut W`),
    /// through std::io::FmtAdapter (contract 3.5.3: `FmtAdapter::finish`'s
    /// io::Result). Known divergence: the trait need not be in scope
    /// (rustc's E0599 without it; real code has the import, and the check
    /// cost 176 B).
    fn write_dst(&mut self, dst: ExprId, t: TyId) -> TyId {
        let mut x = t;
        while let Some(TyKind::Ref(Mutbl::Mut, y)) = self.kind_of(x) {
            x = y;
        }
        let string = matches!(self.kind_of(x), Some(TyKind::Adt(a, _)) if Some(a) == self.s.lang_string);
        if string || !self.is_formatter_ref(t) {
            let io = self.s.io_lang[0].filter(|&w| !string && self.has_impl_of(w, x));
            let fin = self.s.adapter_fn(b"finish");
            if let (Some(w), Some(f)) = (io, fin) {
                self.obligs.push((self.ast[dst].sp, x, w, Vec::new()));
                if x == t {
                    self.mark_mut(dst);
                }
                return self.sig_of(f, &[x]).1;
            }
            if string {
                if x == t {
                    self.mark_mut(dst);
                }
            } else {
                let m = cat(&["`write!` to `", &self.tys(t), "` (a `&mut fmt::Formatter`, a String or an io::Write)"]);
                self.s.unsupported(self.file, self.ast[dst].sp, &m);
            }
        }
        self.s.fmt_result
    }

    /// E0277 unless `t` implements Display (or Debug).
    /// `&mut fmt::Formatter` (through any further references).
    fn is_formatter_ref(&mut self, t: TyId) -> bool {
        let Some(TyKind::Ref(Mutbl::Mut, mut x)) = self.kind_of(t) else { return false };
        loop {
            match self.kind_of(x) {
                Some(TyKind::Ref(Mutbl::Mut, y)) => x = y,
                Some(TyKind::Adt(a, _)) => return Some(a) == self.s.formatter,
                _ => return false,
            }
        }
    }

    fn need_fmt(&mut self, sp: Sp, t: TyId, debug: bool) {
        let tr = if debug { self.s.debug_trait } else { self.s.display_trait };
        self.obligs.push((sp, t, tr, Vec::new()));
    }

    /// The obligations, their types now known (E0277).
    /// The obligations, their types now known (E0277); whether one failed.
    /// `known` (G49, a body with a type left unknown): only those whose type
    /// and written arguments are decided, as rustc reports an unmet bound
    /// on a known type (`"2.5".parse::<f64>()` without `FromStr for f64`)
    /// rather than the associated type it left unknown.
    fn check_obligations(&mut self, known: bool) -> bool {
        let obligs = core::mem::take(&mut self.obligs);
        let fallback = self.s.p.unit;
        let mut any = false;
        for (sp, t, tr, mut args) in obligs {
            if known {
                args.truncate(self.s.traits.get(tr as usize).map_or(0, |x| x.declared) as usize);
                if [t].iter().chain(&args).any(|&x| self.inf.has_vars(&self.s.tcx, x)) {
                    continue;
                }
            }
            let t = self.inf.resolve(&mut self.s.tcx, t, fallback);
            let args: Vec<TyId> = args.iter().map(|&a| self.inf.resolve(&mut self.s.tcx, a, fallback)).collect();
            // about a closure whose kind and captures come with its IR:
            // checked after it (Sema::closure_obligs)
            if self.s.mentions_pending(t) || args.iter().any(|&a| self.s.mentions_pending(a)) {
                if !known {
                    self.s.closure_obligs.push((self.file, sp, t, tr, args));
                }
                continue;
            }
            if self.s.implements(t, tr, &args, &self.env, self.copy) {
                continue;
            }
            self.s.unmet_bound(self.file, sp, t, tr, &args);
            any = true;
        }
        any
    }

    /// The bounds of generic `f` at `args`, as obligations of this call.
    /// Types still unknown in an obligation whose Self is known (at its
    /// head): from the one where-clause bound on that Self, else from the
    /// one impl that unifies, as rustc's selection; a selected impl's own
    /// where-clauses are selected in turn (`None.into()`: the blanket
    /// `impl<T, U: From<T>> Into<U> for T` gives `S: From<Option<?T>>`,
    /// which decides `?T`), for inference only (the obligations are
    /// checked as a whole later). Each obligation is tried once; a round
    /// that decided something tries the rest again.
    /// select_pending when `t` still has variables to decide.
    fn settle(&mut self, t: TyId) {
        if !self.obligs.is_empty() && self.inf.has_vars(&self.s.tcx, t) {
            self.select_pending();
        }
    }

    fn select_pending(&mut self) {
        let mut list: Vec<(TyId, u32, Vec<TyId>)> = self.obligs.iter().map(|o| (o.1, o.2, o.3.clone())).collect();
        let mut tried = alloc::vec![false; list.len()];
        loop {
            let mut progress = false;
            let mut k = 0;
            while k < list.len() {
                let (t, tr, args) = list[k].clone();
                if tried[k] {
                    k += 1;
                    continue;
                }
                let st = self.sh(t);
                if is_var(st) {
                    // `{integer}: Tr` with Tr's one impl that may apply for
                    // an integer type (rustc's: `let y = 7; y.twice()`, impl
                    // for i64 only, makes y an i64); then as any other
                    if self.inf.var_kind(st).is_some_and(|v| matches!(v, VarKind::Int | VarKind::Float)) {
                        let hits = self.impls_for(tr, st, &args);
                        if let [i] = self.unifying(hits, t, &args)[..] {
                            let iv = self.impl_at(i, t, &args).0;
                            // G193: a blanket impl (`impl<T, U: From<T>>
                            // Into<U> for T`): its where-clauses decide
                            // (`Option<u32>: From<{integer}>` gives u32)
                            if matches!(self.s.tcx.kind(self.s.impls.self_ty(i)), TyKind::Param(_)) {
                                tried[k] = true;
                                self.impl_bounds_at(i, &iv, &mut list, &mut tried);
                            }
                            progress = true;
                        }
                    }
                    k += 1;
                    continue;
                }
                tried[k] = true;
                k += 1;
                // an array's IntoIterator is its equivalent's (G3a): `[{integer}; 3]`
                // as `Vec<{integer}>`
                if Some(tr) == self.s.iter_lang[2] {
                    if let Some(e) = self.array_equiv(st) {
                        list.push((e, tr, args));
                        tried.push(false);
                        progress = true;
                        continue;
                    }
                }
                // `C: FnOnce<A, O>` of a callable: its signature
                if self.s.fn_kind(tr).is_some() {
                    if let Some((ps, r)) = self.fn_sig_of(st) {
                        let tup = self.mk(TyKind::Tuple(ps));
                        self.unify(args[0], tup);
                        self.unify(args[1], r);
                        progress = true;
                        continue;
                    }
                }
                let has_vars = self.inf.has_vars(&self.s.tcx, st);
                if !has_vars && !args.iter().any(|&a| self.inf.has_vars(&self.s.tcx, a)) {
                    continue;
                }
                if !has_vars {
                    let rt = self.inf.resolve(&mut self.s.tcx, st, st);
                    // (a dyn's own bound too, G137: `dyn Src<Out = u32>:
                    // Src<Out = ?v>` gives ?v)
                    let dynb = self.s.dyn_bounds(rt);
                    let envs: Vec<Vec<TyId>> = self.env.iter().chain(&dynb).filter(|b| b.tr == tr && b.ty == rt).map(|b| b.args.clone()).collect();
                    if let [ea] = &envs[..] {
                        for (&a, &x) in args.iter().zip(ea.iter()) {
                            self.unify(a, x);
                        }
                        progress = true;
                        continue;
                    }
                    if !envs.is_empty() {
                        continue;
                    }
                }
                // the impls that may apply, by Self and by the trait's
                // arguments (`PartialEq::eq(&a, &None)`: Rhs `Option<?T>`)
                let hits0 = self.impls_for(tr, st, &args);
                let hits = self.unifying(hits0.clone(), t, &args);
                let ok = self.s.op_k(tr);
                if hits.is_empty() && (Some(tr) == self.s.peq_trait && args.len() == 1 || ok.is_some()) && !has_vars {
                    // the compiler-known `PartialEq<Self>` (derived, tuples,
                    // ..), a primitive's operators (`Rhs = Output = Self`; a
                    // shift's Output only, at an integer)
                    let rt = self.inf.resolve(&mut self.s.tcx, st, st);
                    let sh = ok.is_some_and(|k| matches!(k, 15 | 16 | 20 | 21));
                    if if sh { matches!(self.s.tcx.kind(rt), TyKind::Int(_)) } else { args.len() <= 2 && self.s.implements(rt, tr, &[rt, rt][..args.len()], &self.env, self.copy) } {
                        for &a in args.iter().skip(sh as usize) {
                            self.unify(a, t);
                        }
                        progress = true;
                    }
                    continue;
                }
                // `i32::from(x)` or `s.partial_cmp(&x)` with x's type
                // pending: a compiler-known impl (the lossless conversions; a
                // derived `PartialOrd<S>`) is beside the one written impl
                // (`From<T> for T`, `PartialOrd<u16> for S`), so that one
                // isn't the only one (from-run)
                let scalar = matches!(self.kind_of(st), Some(TyKind::Int(_) | TyKind::Float(_) | TyKind::Char));
                let from = Some(tr) == self.s.from_trait;
                // `Vec::from([1, 2])`: the array's element is the Vec's T
                let elem = if from { self.s.from_array_elem(st) } else { None };
                if let (Some(x), Some(TyKind::Array(el, _))) = (elem, args.first().and_then(|&a| self.kind_of(a))) {
                    self.unify(el, x);
                    progress = true;
                    continue;
                }
                let known = (scalar || elem.is_some()) && from || self.s.is_cmp_trait(tr) && self.derived_head(tr, st);
                if known && args.first().is_some_and(|&a| is_var(self.sh(a))) {
                    continue;
                }
                let hits = self.may_apply(hits, t, &args);
                if let [i] = hits[..] {
                    let iv = self.impl_at(i, t, &args).0;
                    self.impl_bounds_at(i, &iv, &mut list, &mut tried);
                    progress = true;
                }
            }
            if !progress {
                break;
            }
        }
    }

    /// G218: of several `hits`, those whose where-clauses may hold at `t`
    /// and `args`, two levels down (rustc's winnowing by evaluation): at
    /// `[u8; 0]: TryFrom<Vec<_>>`, TryFrom's blanket `U: Into<T>` needs
    /// `[u8; 0]: From<Vec<_>>`, which nothing gives, so Vec's impl decides.
    #[inline(never)]
    fn may_apply(&mut self, hits: Vec<usize>, t: TyId, args: &[TyId]) -> Vec<usize> {
        if hits.len() < 2 {
            return hits;
        }
        let mut v = hits.clone();
        v.retain(|&i| self.impl_may_hold(i, t, args, 2));
        if v.is_empty() { hits } else { v }
    }

    /// Whether impl `i` unifies with `t` and `args` and (`d` > 0) its
    /// where-clauses may hold there; nothing stays bound.
    fn impl_may_hold(&mut self, i: usize, t: TyId, args: &[TyId], d: u32) -> bool {
        let saved = self.inf.snapshot();
        let (iv, _, mut ok) = self.impl_at(i, t, args);
        if ok && d > 0 {
            for b in self.s.impls[i].bounds.clone() {
                let bt = self.s.tcx.subst(b.ty, &iv);
                let ba: Vec<TyId> = b.args.iter().map(|&x| self.s.tcx.subst(x, &iv)).collect();
                if !self.oblig_may_hold(bt, b.tr, &ba, d - 1) {
                    ok = false;
                    break;
                }
            }
        }
        self.inf.rollback(saved);
        self.inf.release();
        ok
    }

    /// Whether `t: tr<args>` may hold: not known yet, a builtin or a bound
    /// may give it, or an impl may (`impl_may_hold` at `d`).
    fn oblig_may_hold(&mut self, t: TyId, tr: u32, args: &[TyId], d: u32) -> bool {
        let st = self.sh(t);
        if is_var(st) {
            return true;
        }
        // (From's: only the lossless scalar ones, an array into a collection)
        let known = if Some(tr) == self.s.from_trait {
            matches!(self.kind_of(st), Some(TyKind::Int(_) | TyKind::Float(_) | TyKind::Char)) || self.s.from_array_elem(st).is_some()
        } else {
            self.s.compiler_known(tr)
        };
        if known || self.env.iter().any(|e| e.tr == tr) || matches!(self.kind_of(st), Some(TyKind::Dyn(..) | TyKind::Param(_) | TyKind::Closure(..))) {
            return true;
        }
        let hits = self.impls_for(tr, st, args);
        hits.into_iter().any(|j| self.impl_may_hold(j, st, args, d))
    }

    /// Impl `i`'s where-clauses at `iv`, onto select_pending's list.
    #[inline(never)]
    fn impl_bounds_at(&mut self, i: usize, iv: &[TyId], list: &mut Vec<(TyId, u32, Vec<TyId>)>, tried: &mut Vec<bool>) {
        for b in self.s.impls[i].bounds.clone() {
            let a = b.args.iter().map(|&x| self.s.tcx.subst(x, iv)).collect();
            list.push((self.s.tcx.subst(b.ty, iv), b.tr, a));
            tried.push(false);
        }
    }

    fn push_obligations(&mut self, sp: Sp, f: FnId, args: &[TyId]) {
        let bounds = self.s.fninfo[f.0 as usize].bounds.clone();
        for b in bounds {
            let t = self.s.tcx.subst(b.ty, args);
            let a = b.args.iter().map(|&x| self.s.tcx.subst(x, args)).collect();
            self.obligs.push((sp, t, b.tr, a));
        }
        let cp = self.s.tcx.func(f).copy_params;
        for (k, &a) in args.iter().enumerate() {
            if k < 64 && cp & (1u64 << k) != 0 {
                self.obligs.push((sp, a, super::traits::COPY, Vec::new()));
            }
        }
    }

    /// Whether a bound's (rigid) Rhs `a` may be the operand type `p`.
    fn rhs_may_be(&mut self, a: TyId, p: TyId) -> bool {
        let p = self.sh(p);
        if is_var(p) {
            return match self.inf.var_kind(p) {
                Some(VarKind::Int) => matches!(self.s.tcx.kind(a), TyKind::Int(_)),
                Some(VarKind::Float) => matches!(self.s.tcx.kind(a), TyKind::Float(_)),
                _ => true,
            };
        }
        self.inf.has_vars(&self.s.tcx, p) || self.inf.resolve(&mut self.s.tcx, p, p) == a
    }

    /// Whether impl pattern `pat` (its `Param`s wildcards) may match `t`
    /// (its unbound inference variables wildcards too).
    fn may_match(&self, pat: TyId, t: TyId) -> bool {
        let kp = self.s.tcx.kind(pat).clone();
        let Some(kt) = self.kind_of(t) else {
            // an integer (float) literal's type is an integer (float) type
            let st = self.inf.shallow(t);
            return match self.inf.var_kind(st) {
                Some(VarKind::Int) => matches!(kp, TyKind::Param(_) | TyKind::Int(_)),
                Some(VarKind::Float) => matches!(kp, TyKind::Param(_) | TyKind::Float(_)),
                _ => true,
            };
        };
        match (kp, kt) {
            (TyKind::Param(_), _) => true,
            (TyKind::Ref(m, x), TyKind::Ref(n, y)) | (TyKind::RawPtr(m, x), TyKind::RawPtr(n, y)) => m == n && self.may_match(x, y),
            (TyKind::Array(x, n), TyKind::Array(y, k)) => (n == k || n.max(k) >= crate::ty::LENP) && self.may_match(x, y),
            (TyKind::Slice(x), TyKind::Slice(y)) => self.may_match(x, y),
            (TyKind::Tuple(xs), TyKind::Tuple(ys)) => xs.len() == ys.len() && xs.iter().zip(ys.iter()).all(|(&x, &y)| self.may_match(x, y)),
            (TyKind::Adt(a, xs), TyKind::Adt(b, ys)) => a == b && xs.iter().zip(ys.iter()).all(|(&x, &y)| self.may_match(x, y)),
            (TyKind::Dyn(a, xs), TyKind::Dyn(b, ys)) => a == b && xs.iter().zip(ys.iter()).all(|(&x, &y)| self.may_match(x, y)),
            (a, b) => a == b,
        }
    }

    /// The trait items named `name` that `t` (as Self) may have: from the
    /// body's bounds when `t` is one of its type parameters, else from the
    /// impls of the traits in scope. With the trait arguments a bound
    /// gives.
    fn trait_cands(&mut self, t: TyId, name: Sym) -> Vec<(u32, u32, Option<Vec<TyId>>)> {
        let st = self.sh(t);
        let mut out: Vec<(u32, u32, Option<Vec<TyId>>)> = Vec::new();
        // a dyn's trait and supertraits, as a parameter's bounds (3.4.6)
        let dynb = if is_var(st) { Vec::new() } else { self.s.dyn_bounds(st) };
        if !is_var(st) && (matches!(self.s.tcx.kind(st), TyKind::Param(_)) || !dynb.is_empty()) {
            for b in self.env.iter().chain(&dynb) {
                if b.ty != st || b.tr == super::traits::COPY {
                    continue;
                }
                if let Some(k) = out.iter().position(|c| c.0 == b.tr) {
                    // a method's `where Self: It<Item = (A, B)>` restating
                    // its own trait: its arguments, not the trait's own (G32)
                    if self.own_trait == Some(b.tr) && Some(st) == self.self_ty {
                        out[k].2 = Some(b.args.clone());
                    }
                    continue;
                }
                if let Some(i) = self.s.traits[b.tr as usize].items.iter().position(|x| x.name == name) {
                    out.push((b.tr, i as u32, Some(b.args.clone())));
                }
            }
            // none: a blanket impl's, below (`impl<I: It> IntoIt for I`);
            // not for a trait's own Self, which is ?Sized where such an
            // impl's T is Sized (rsc doesn't track sizedness: rustc's
            // issue-93078 autorefs to `&mut Self` instead)
            if !out.is_empty() || self.own_trait.is_some() && Some(st) == self.self_ty {
                return out;
            }
        }
        if is_var(st) {
            // an integer or float literal's type: Clone, PartialEq and
            // PartialOrd are compiler-known for every such type, Eq and Ord
            // for the integers (`let x = 5; x.clone()`, `x.max(3)`); Into
            // the blanket impl's (`let m: M = 2.5.into()`); then, below, the
            // traits in scope with an impl that may apply (a blanket one,
            // `5.to_string()`, or one for an integer type)
            let int = self.inf.var_kind(st) == Some(VarKind::Int);
            if !int && self.inf.var_kind(st) != Some(VarKind::Float) {
                return out;
            }
            for (tr, rhs) in [(self.s.clone_trait, false), (self.s.peq_trait, true), (self.s.pord_trait, true), (if int { self.s.ord_trait } else { None }, false), (self.s.into_trait, false)] {
                let Some(tr) = tr else { continue };
                if let Some(i) = self.s.traits[tr as usize].items.iter().position(|x| x.name == name) {
                    out.push((tr, i as u32, if rhs { Some(alloc::vec![st]) } else { None }));
                }
            }
        }
        for tr in 0..self.s.traits.len() as u32 {
            if out.iter().any(|c| c.0 == tr) {
                continue;
            }
            let Some(i) = self.s.traits[tr as usize].items.iter().position(|x| x.name == name) else { continue };
            let tname = self.s.traits[tr as usize].name;
            if self.own_trait != Some(tr) && self.s.lookup(self.scope, tname, Ns::Type) != Some(Def::Trait(tr)) {
                continue;
            }
            // (an impl whose bounds fail for a known `st` is no candidate:
            // `impl<I: Tr> Tr for &mut I` at `&mut [T]`)
            let known_st = (!self.inf.has_vars(&self.s.tcx, st)).then(|| self.inf.resolve(&mut self.s.tcx, st, st));
            let mut hit = false;
            for k in 0..self.s.impls.len() {
                if self.s.impls.tr(k) != tr || !self.may_match(self.s.impls.self_ty(k), st) {
                    continue;
                }
                // (or an inferred one's: G121, a trait's `as_ref` beside
                // Option's own at `&mut Option<{integer}>`)
                let fails = match known_st {
                    Some(t) => self.s.impl_fails(k, t, &self.env, self.copy),
                    None => !is_var(self.sh(st)) && self.blanket_fails(k, st),
                };
                if !fails {
                    hit = true;
                    break;
                }
            }
            if !hit && Some(tr) == self.s.iter_lang[2] {
                hit = self.array_equiv(st).is_some();
            }
            if !hit && Some(tr) == self.s.from_trait {
                hit = self.s.from_array_elem(st).is_some();
            }
            let cmp = self.s.is_cmp_trait(tr);
            let known = cmp || Some(tr) == self.s.clone_trait || Some(tr) == self.s.default_trait || self.s.op_k(tr).is_some() || Some(tr) == self.s.hash_lang[0];
            let mut hint = None;
            if !hit && (self.s.traits[tr as usize].fmt.is_some() || known) && !self.inf.has_vars(&self.s.tcx, st) {
                let t = self.inf.resolve(&mut self.s.tcx, st, st);
                // PartialEq and PartialOrd at `Rhs = Self`
                let args: Vec<TyId> = if self.s.traits[tr as usize].generics == 1 { alloc::vec![t] } else { Vec::new() };
                hit = self.s.select(t, tr, &args, &self.env, self.copy) == Some(super::traits::Sel::Builtin);
                if hit && !args.is_empty() {
                    hint = Some(args);
                }
            } else if !hit && known && self.derived_head(tr, st) {
                // `Some(1).cmp(&None)`: a derived ADT, its arguments still
                // inferred (the obligation checks them)
                hit = true;
                if self.s.traits[tr as usize].generics == 1 {
                    hint = Some(alloc::vec![st]);
                }
            }
            if hit {
                out.push((tr, i as u32, hint));
            }
        }
        out
    }

    /// Whether `t` is an ADT deriving `tr` (Clone or a comparison trait).
    /// Sema::array_iter of `t`, its referent resolved as far as known.
    fn array_equiv(&mut self, t: TyId) -> Option<TyId> {
        let t = self.sh(t);
        if is_var(t) {
            return None;
        }
        let t = match *self.s.tcx.kind(t) {
            TyKind::Ref(m, a) => {
                let a = self.sh(a);
                self.mk(TyKind::Ref(m, a))
            }
            _ => t,
        };
        self.s.array_iter(t)
    }

    fn derived_head(&self, tr: u32, t: TyId) -> bool {
        let Some(TyKind::Adt(a, _)) = self.kind_of(t) else { return false };
        let info = &self.s.adtinfo[a.0 as usize];
        let (s, t) = (&self.s, Some(tr));
        t == s.clone_trait && info.derive_clone
            || t == s.peq_trait && info.derive_eq
            || t == s.eq_trait && info.derive_total_eq
            || t == s.pord_trait && info.derive_pord
            || t == s.ord_trait && info.derive_ord
            || t == s.default_trait && info.derive_default.is_some()
    }

    /// Fresh type arguments `[Self, trait args, own]` for trait item
    /// `(tr, idx)` with Self `t`, the trait arguments from `hint` (a bound)
    /// or from the one impl that may match.
    fn trait_item_args(&mut self, tr: u32, idx: u32, t: TyId, hint: Option<Vec<TyId>>) -> (FnId, Vec<TyId>) {
        let decl = self.s.traits[tr as usize].items[idx as usize].decl;
        let g = self.s.tcx.func(decl).generics;
        let tg = self.s.traits[tr as usize].generics as usize;
        let args: Vec<TyId> = (0..g).map(|_| self.inf.new_var(VarKind::Gen)).collect();
        self.unify(args[0], t);
        match hint {
            Some(h) => {
                for (j, &x) in h.iter().enumerate() {
                    self.unify(args[1 + j], x);
                }
            }
            None if tg > 0 => {
                let hits = self.impls_for(tr, t, &[]);
                // a derived `Rhs = Self` beside the one user impl: the
                // argument's type selects (`s.eq(&t)`, `s.eq(&5)`)
                let derived = self.s.is_cmp_trait(tr) && self.derived_head(tr, t) || Some(tr) == self.s.from_trait;
                if let ([i], false) = (&hits[..], derived) {
                    let a1 = args[1..].to_vec();
                    self.impl_at(*i, t, &a1);
                }
            }
            None => {}
        }
        (decl, args)
    }

    /// `Ty::item` / `T::item` / `Self::item`: a trait item of a type.
    fn type_relative(&mut self, e: ExprId, path: ast::PathId) -> Option<TyId> {
        let pa = self.ast[path];
        if pa.global {
            return None;
        }
        let segs: Vec<ast::PathSeg> = self.ast.list(pa.segs).to_vec();
        if let Some(qt) = pa.qself {
            // `<T as Trait>::item` (a one-segment trait path), `<T>::item`
            // (G177: the trait's path may have modules, `<T as fmt::Display>`)
            let q = pa.qpos as usize;
            if segs.len() != q + 1 {
                return None;
            }
            let ty = self.s.resolve_ty(self.ast, qt, self.scope, self.self_ty, self.file, Some(&mut self.inf));
            let item = segs[q];
            if q == 0 {
                let cands = self.trait_cands(ty, item.name);
                return self.trait_item_value(e, ty, item, cands);
            }
            let ts = segs[q - 1];
            let tr = self.s.trait_at(self.scope, &segs[..q])?;
            let Some(idx) = self.s.traits[tr as usize].items.iter().position(|x| x.name == item.name) else {
                let m = cat(&["cannot find method or associated constant `", self.s.name(item.name), "` in trait `", self.s.name(ts.name), "`"]);
                self.err(item.sp, "E0576", m);
                return Some(self.err_ty());
            };
            let tg = self.s.traits[tr as usize].generics as usize;
            let defaults = self.s.traits[tr as usize].self_defaults;
            let declared = self.s.traits[tr as usize].declared as usize;
            let given = match ts.args {
                Some(ga) => self.angle_types_upto(ga, declared, ts.sp)?,
                None => Vec::new(),
            };
            // missing trailing arguments: their `= Self` defaults (`<i32 as
            // Mul>`: Rhs i32), else (and the associated types) inferred
            let all = (given.len()..declared).all(|j| defaults >> j & 1 != 0);
            let hint = if tg == 0 || given.is_empty() && !all {
                None
            } else {
                let mut h = Vec::with_capacity(tg);
                for j in 0..tg {
                    h.push(match given.get(j) {
                        Some(&t) => t,
                        None if all && j < declared => ty,
                        None => self.inf.new_var(VarKind::Gen),
                    });
                }
                Some(h)
            };
            return self.trait_item_value(e, ty, item, alloc::vec![(tr, idx as u32, hint)]);
        }
        let n = segs.len();
        if n < 2 {
            return None;
        }
        let (s0, s1) = (segs[n - 2], segs[n - 1]);
        // `m::S::from`, `std::io::Error::from`: the modules first (G31)
        let sc = self.s.mod_scope(self.scope, &segs[..n - 2])?;
        let ty = if s0.name == sym::SELF_UPPER && n == 2 {
            self.self_ty?
        } else {
            match if n == 2 { self.s.lookup(sc, s0.name, Ns::Type) } else { self.s.lookup_in(sc, s0.name, Ns::Type) }? {
                Def::Prim(t) => t,
                Def::TyAlias(t) => self.alias_at(t, s0)?,
                Def::Adt(a) => {
                    let n = self.s.adtinfo[a.0 as usize].params as usize;
                    let args = match s0.args {
                        Some(ga) => self.angle_types(ga, n, s0.sp)?,
                        None => (0..n).map(|_| self.inf.new_var(VarKind::Gen)).collect(),
                    };
                    self.adt_ty(a, args)
                }
                _ => return None,
            }
        };
        let cands = self.trait_cands(ty, s1.name);
        self.trait_item_value(e, ty, s1, cands)
    }

    /// Alias type `t` as path segment `s0` names it: its own arguments
    /// given (`A::<T>`), or inferred.
    fn alias_at(&mut self, t: TyId, s0: ast::PathSeg) -> Option<TyId> {
        let n = super::traits::alias_arity(&self.s.tcx, t) as usize;
        if n == 0 {
            return Some(t);
        }
        let args = match s0.args {
            Some(ga) => self.angle_types(ga, n, s0.sp)?,
            None => (0..n).map(|_| self.inf.new_var(VarKind::Gen)).collect(),
        };
        Some(self.s.tcx.subst(t, &args))
    }

    /// Path `e` as trait item `s1` of `ty`, one of `cands`.
    fn trait_item_value(&mut self, e: ExprId, ty: TyId, s1: ast::PathSeg, cands: Vec<(u32, u32, Option<Vec<TyId>>)>) -> Option<TyId> {
        let (tr, idx, hint) = match cands.len() {
            // G93: str's compiler-known methods as fns (`.map(str::len)`)
            0 => {
                let k = [&b"len"[..], b"is_empty", b"as_bytes"].iter().position(|&n| n == self.s.sy.get(s1.name));
                if let (Some(TyKind::Str), Some(k)) = (self.kind_of(ty), k) {
                    let f = crate::ir::build::str_fn(self.s, k as u8);
                    self.t.res[e.index()] = Res::Fn(f);
                    return Some(self.mk(TyKind::FnDef(f, Vec::new())));
                }
                return None;
            }
            1 => cands.into_iter().next()?,
            _ => {
                let m = cat(&["multiple applicable items in scope: `", self.s.name(s1.name), "`"]);
                self.err(s1.sp, "E0034", m);
                return Some(self.err_ty());
            }
        };
        let (decl, args) = self.trait_item_args(tr, idx, ty, hint);
        let tg = self.s.traits[tr as usize].generics;
        if let Some(ga) = s1.args {
            let own = self.s.tcx.func(decl).generics - 1 - tg;
            if let Some(ts) = self.angle_types(ga, own as usize, s1.sp) {
                for (j, t) in ts.into_iter().enumerate() {
                    self.unify(args[(1 + tg) as usize + j], t);
                }
            }
        }
        if tr == self.s.drop_trait {
            self.err(self.ast[e].sp, "E0040", String::from("explicit use of destructor method"));
        }
        self.push_obligations(self.ast[e].sp, decl, &args);
        if let FnSrc::AssocConst(_) = self.s.fninfo[decl.0 as usize].src {
            self.t.res[e.index()] = Res::ConstFn(decl);
            let r = self.sig_of(decl, &args).1;
            self.t.margs.push((e.index() as u32, args));
            return Some(r);
        }
        self.t.res[e.index()] = Res::Fn(decl);
        Some(self.mk(TyKind::FnDef(decl, args)))
    }
}

