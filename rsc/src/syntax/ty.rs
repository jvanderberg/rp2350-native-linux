//! Types, paths, generic arguments, generic parameters, bounds and where
//! clauses.

use super::ast::*;
use super::intern::{sym, Sym};
use super::parse::{sp_of, Fail, PResult, Parser};
use super::token::T;

#[derive(Clone, Copy, PartialEq, Eq)]
enum PathMode {
    /// generic arguments need `::<` (turbofish)
    Expr,
    /// `Vec<T>`, `Fn(A) -> B`
    Type,
    /// no generic arguments: `use`, `pub(in ...)`, attributes, macros
    Mod,
}

impl Parser {
    pub(super) fn ty(&mut self) -> PResult<TyId> {
        self.ty_p(true)
    }

    /// A type where `dyn A + B` may not take the `+` (after `&`, `as`,
    /// `->` inside `Fn()`).
    pub(super) fn ty_no_plus(&mut self) -> PResult<TyId> {
        self.ty_p(false)
    }

    fn ty_p(&mut self, plus: bool) -> PResult<TyId> {
        self.enter()?;
        let r = self.ty_inner(plus);
        self.leave();
        r
    }

    fn mk_ty(&mut self, kind: TyKind, lo: u32) -> TyId {
        let sp = self.sp_from(lo);
        self.ast.push(Ty { kind, sp })
    }

    fn ty_inner(&mut self, plus: bool) -> PResult<TyId> {
        let t = self.cur();
        let lo = t.lo;
        match t.kind {
            T::OpenParen => {
                self.bump();
                if self.eat(T::CloseParen) {
                    return Ok(self.mk_ty(TyKind::Tuple(List::EMPTY), lo));
                }
                let first = self.ty()?;
                if self.eat(T::CloseParen) {
                    return Ok(self.mk_ty(TyKind::Paren(first), lo));
                }
                self.expect(T::Comma)?;
                let m = self.mark::<TyId>();
                self.spush(first);
                while !self.is(T::CloseParen) {
                    let x = self.ty()?;
                    self.spush(x);
                    if !self.eat(T::Comma) {
                        break;
                    }
                }
                self.expect(T::CloseParen)?;
                let l = self.finish(m);
                Ok(self.mk_ty(TyKind::Tuple(l), lo))
            }
            T::Not => {
                self.bump();
                Ok(self.mk_ty(TyKind::Never, lo))
            }
            T::Underscore => {
                self.bump();
                Ok(self.mk_ty(TyKind::Infer, lo))
            }
            T::And | T::AndAnd => {
                self.eat_amp();
                let lt = if self.is(T::Lifetime) {
                    let l = self.bump();
                    Some(self.ident_sym(l))
                } else {
                    None
                };
                let m = if self.eat(T::Mut) { Mutability::Mut } else { Mutability::Not };
                let inner = self.ty_no_plus()?;
                Ok(self.mk_ty(TyKind::Ref(lt, m, inner), lo))
            }
            T::Star => {
                self.bump();
                let m = if self.eat(T::Mut) {
                    Mutability::Mut
                } else if self.eat(T::Const) {
                    Mutability::Not
                } else {
                    return Err(self.expected("`mut` or `const`"));
                };
                let inner = self.ty_no_plus()?;
                Ok(self.mk_ty(TyKind::Ptr(m, inner), lo))
            }
            T::OpenBracket => {
                self.bump();
                let elem = self.ty()?;
                if self.eat(T::Semi) {
                    let n = self.expr()?;
                    self.expect(T::CloseBracket)?;
                    return Ok(self.mk_ty(TyKind::Array(elem, n), lo));
                }
                self.expect(T::CloseBracket)?;
                Ok(self.mk_ty(TyKind::Slice(elem), lo))
            }
            T::Fn | T::Unsafe | T::Extern => self.fn_ty(List::EMPTY, lo),
            T::For => {
                let hr = self.for_lifetimes()?;
                if matches!(self.kind(), T::Fn | T::Unsafe | T::Extern) {
                    return self.fn_ty(hr, lo);
                }
                // `for<'a> Trait<'a>`: a bare trait object
                let path = self.path_type()?;
                let m = self.mark::<Bound>();
                self.spush(Bound::Trait(hr, false, path));
                let l = self.finish(m);
                Ok(self.mk_ty(TyKind::TraitObject(l), lo))
            }
            T::Impl => {
                self.bump();
                let b = self.bounds(plus)?;
                Ok(self.mk_ty(TyKind::ImplTrait(b), lo))
            }
            T::Dyn => {
                self.bump();
                let b = self.bounds(plus)?;
                Ok(self.mk_ty(TyKind::TraitObject(b), lo))
            }
            T::Ident | T::SelfLower | T::SelfUpper | T::Super | T::Crate | T::PathSep | T::Lt | T::Shl => {
                let path = self.path_type()?;
                if self.is(T::Not) && matches!(self.peek_kind(1), T::OpenParen | T::OpenBracket | T::OpenBrace) {
                    let m = self.mac_call(path, lo)?;
                    return Ok(self.mk_ty(TyKind::Macro(m), lo));
                }
                Ok(self.mk_ty(TyKind::Path(path), lo))
            }
            _ => Err(self.expected("type")),
        }
    }

    /// `unsafe extern "C" fn(A, b: B, ...) -> R`
    fn fn_ty(&mut self, hr: List<GenericParam>, lo: u32) -> PResult<TyId> {
        let is_unsafe = self.eat(T::Unsafe);
        let abi = if self.eat(T::Extern) { Some(self.abi()) } else { None };
        self.expect(T::Fn)?;
        self.expect(T::OpenParen)?;
        let m = self.mark::<TyId>();
        let mut variadic = false;
        while !self.is(T::CloseParen) {
            self.outer_attrs()?;
            if self.eat(T::DotDotDot) {
                variadic = true;
                self.eat(T::Comma);
                break;
            }
            // an optional parameter name
            if (self.is(T::Ident) || self.is(T::Underscore)) && self.peek_kind(1) == T::Colon {
                self.bump();
                self.bump();
            }
            let x = self.ty()?;
            self.spush(x);
            if !self.eat(T::Comma) {
                break;
            }
        }
        self.expect(T::CloseParen)?;
        let params = self.finish(m);
        let ret = if self.eat(T::RArrow) { Some(self.ty_no_plus()?) } else { None };
        let f = self.ast.push(FnTy { hr, is_unsafe, abi, params, variadic, ret });
        Ok(self.mk_ty(TyKind::Fn(f), lo))
    }

    /// After `extern`: the ABI string, or `"C"` when there is none.
    pub(super) fn abi(&mut self) -> Sym {
        let t = self.cur();
        if t.kind == T::Str || t.kind == T::RawStr {
            self.bump();
            let s = self.lx.text(t.lo, t.hi);
            let first = s.iter().position(|&c| c == b'"').unwrap_or(0);
            let last = s.iter().rposition(|&c| c == b'"').unwrap_or(0);
            let v = if last > first { s[first + 1..last].to_vec() } else { alloc::vec::Vec::new() };
            return self.sy.intern(&v);
        }
        sym::C
    }

    /// `for<'a, 'b>`
    pub(super) fn for_lifetimes(&mut self) -> PResult<List<GenericParam>> {
        self.expect(T::For)?;
        if !self.is(T::Lt) {
            return Err(self.expected("`<`"));
        }
        self.generic_params()
    }

    /// `A + B + 'a + ?Sized` (one bound unless `plus`). May be empty.
    pub(super) fn bounds(&mut self, plus: bool) -> PResult<List<Bound>> {
        let m = self.mark::<Bound>();
        loop {
            if !self.can_begin_bound() {
                break;
            }
            let b = self.bound()?;
            self.spush(b);
            if !plus || !self.eat(T::Plus) {
                break;
            }
        }
        Ok(self.finish(m))
    }

    fn can_begin_bound(&mut self) -> bool {
        matches!(
            self.kind(),
            T::Lifetime
                | T::Question
                | T::For
                | T::OpenParen
                | T::Tilde
                | T::Const
                | T::Ident
                | T::SelfUpper
                | T::SelfLower
                | T::Super
                | T::Crate
                | T::PathSep
                | T::Lt
        )
    }

    fn bound(&mut self) -> PResult<Bound> {
        if self.is(T::Lifetime) {
            let t = self.bump();
            return Ok(Bound::Lifetime(self.ident_sym(t)));
        }
        if self.eat(T::OpenParen) {
            let b = self.bound()?;
            self.expect(T::CloseParen)?;
            return Ok(b);
        }
        let hr = if self.is(T::For) { self.for_lifetimes()? } else { List::EMPTY };
        let maybe = self.eat(T::Question);
        // `~const Trait` / `const Trait`: accepted, not kept
        if self.eat(T::Tilde) {
            self.expect(T::Const)?;
        } else if self.is(T::Const) {
            self.bump();
        }
        let path = self.path_type()?;
        Ok(Bound::Trait(hr, maybe, path))
    }

    // ------------------------------------------------------------ paths

    pub(super) fn path_expr(&mut self) -> PResult<PathId> {
        self.path(PathMode::Expr)
    }

    pub(super) fn path_type(&mut self) -> PResult<PathId> {
        self.path(PathMode::Type)
    }

    pub(super) fn path_mod(&mut self) -> PResult<PathId> {
        self.path(PathMode::Mod)
    }

    fn path(&mut self, mode: PathMode) -> PResult<PathId> {
        let m = self.mark::<PathSeg>();
        let mut qself = None;
        let mut qpos = 0;
        let mut global = false;
        if mode != PathMode::Mod && (self.is(T::Lt) || self.is(T::Shl)) {
            self.eat_lt();
            let qt = self.ty()?;
            if self.eat(T::As) {
                let tlo = self.lo();
                if self.is(T::PathSep) {
                    self.bump();
                    let sp = self.sp_from(tlo);
                    self.error(sp, "a global path in a qualified path is not supported");
                    return Err(Fail);
                }
                qpos = self.segments(PathMode::Type)?;
            }
            self.expect_gt()?;
            self.expect(T::PathSep)?;
            qself = Some(qt);
        } else if self.eat(T::PathSep) {
            global = true;
        }
        self.segments(mode)?;
        let segs = self.finish(m);
        Ok(self.ast.push(Path { segs, qself, qpos, global }))
    }

    /// Pushes `a::b::c` segments to scratch; returns how many.
    fn segments(&mut self, mode: PathMode) -> PResult<u16> {
        let mut n = 0;
        loop {
            let t = self.cur();
            let name = match t.kind {
                T::Ident => self.ident_sym(t),
                T::SelfLower => sym::SELF_LOWER,
                T::SelfUpper => sym::SELF_UPPER,
                T::Super => sym::SUPER,
                T::Crate => sym::CRATE,
                _ => return Err(self.expected("identifier")),
            };
            self.bump();
            let mut args = None;
            match mode {
                PathMode::Type => {
                    if self.is(T::Lt) || self.is(T::Shl) {
                        args = Some(self.angle_args()?);
                    } else if self.is(T::PathSep) && matches!(self.peek_kind(1), T::Lt | T::Shl) {
                        self.bump();
                        args = Some(self.angle_args()?);
                    } else if self.is(T::OpenParen) {
                        args = Some(self.paren_args()?);
                    }
                }
                PathMode::Expr => {
                    if self.is(T::PathSep) && matches!(self.peek_kind(1), T::Lt | T::Shl) {
                        self.bump();
                        args = Some(self.angle_args()?);
                    }
                }
                PathMode::Mod => {}
            }
            let sp = self.sp_from(t.lo);
            self.spush(PathSeg { name, args, sp });
            n += 1;
            if self.is(T::PathSep)
                && matches!(self.peek_kind(1), T::Ident | T::SelfLower | T::SelfUpper | T::Super | T::Crate)
            {
                self.bump();
                continue;
            }
            return Ok(n);
        }
    }

    /// `<'a, T, 3, Item = U>`
    pub(super) fn angle_args(&mut self) -> PResult<GenericArgsId> {
        if !self.eat_lt() {
            return Err(self.expected("`<`"));
        }
        let m = self.mark::<GenericArg>();
        loop {
            if self.eat_gt() {
                break;
            }
            let a = self.generic_arg()?;
            self.spush(a);
            if !self.eat(T::Comma) {
                self.expect_gt()?;
                break;
            }
        }
        let l = self.finish(m);
        Ok(self.ast.push(GenericArgs::Angle(l)))
    }

    fn generic_arg(&mut self) -> PResult<GenericArg> {
        let t = self.cur();
        match t.kind {
            T::Lifetime => {
                self.bump();
                Ok(GenericArg::Lifetime(self.ident_sym(t)))
            }
            T::Ident if self.peek_kind(1) == T::Eq => {
                self.bump();
                self.bump();
                let name = self.ident_sym(t);
                let ty = self.ty()?;
                Ok(GenericArg::Binding(name, ty))
            }
            T::Ident if self.peek_kind(1) == T::Colon => {
                self.bump();
                self.bump();
                let name = self.ident_sym(t);
                let b = self.bounds(true)?;
                Ok(GenericArg::Constraint(name, b))
            }
            T::OpenBrace => {
                let e = self.block_expr(BlockKind::Normal, None, t.lo)?;
                Ok(GenericArg::Const(e))
            }
            T::Minus => {
                self.bump();
                let l = self.cur();
                if l.kind != T::Int && l.kind != T::Float {
                    return Err(self.expected("numeric literal"));
                }
                self.bump();
                let e = match self.lit_from_token(l) {
                    Some(e) => e,
                    None => return Err(Fail),
                };
                Ok(GenericArg::Const(self.mk(ExprKind::Unary(UnOp::Neg, e), t.lo)))
            }
            k if super::expr::is_lit_token(k) => {
                self.bump();
                match self.lit_from_token(t) {
                    Some(e) => Ok(GenericArg::Const(e)),
                    None => Err(Fail),
                }
            }
            _ => Ok(GenericArg::Type(self.ty()?)),
        }
    }

    /// `(A, B) -> C` after a path segment in a type (`Fn(A, B) -> C`)
    fn paren_args(&mut self) -> PResult<GenericArgsId> {
        self.expect(T::OpenParen)?;
        let m = self.mark::<TyId>();
        while !self.is(T::CloseParen) {
            let x = self.ty()?;
            self.spush(x);
            if !self.eat(T::Comma) {
                break;
            }
        }
        self.expect(T::CloseParen)?;
        let l = self.finish(m);
        let ret = if self.eat(T::RArrow) { Some(self.ty_no_plus()?) } else { None };
        Ok(self.ast.push(GenericArgs::Paren(l, ret)))
    }

    // ------------------------------------------------------------ generics

    /// At `<`: `<'a: 'b, T: Bound = Default, const N: usize>`
    pub(super) fn generic_params(&mut self) -> PResult<List<GenericParam>> {
        if !self.eat_lt() {
            return Err(self.expected("`<`"));
        }
        let m = self.mark::<GenericParam>();
        loop {
            if self.eat_gt() {
                break;
            }
            self.outer_attrs()?;
            let t = self.cur();
            let lo = t.lo;
            let p = match t.kind {
                T::Lifetime => {
                    self.bump();
                    let name = self.ident_sym(t);
                    let b = if self.eat(T::Colon) { self.lifetime_bounds()? } else { List::EMPTY };
                    GenericParam { name, kind: GenericParamKind::Lifetime(b), sp: self.sp_from(lo) }
                }
                T::Const => {
                    self.bump();
                    let name = self.expect_ident()?;
                    self.expect(T::Colon)?;
                    let ty = self.ty()?;
                    let default = if self.eat(T::Eq) {
                        match self.generic_arg()? {
                            GenericArg::Const(e) => Some(e),
                            GenericArg::Type(ty) => match self.ast[ty].kind {
                                TyKind::Path(p) => {
                                    let sp = self.ast[ty].sp;
                                    Some(self.ast.push(Expr { kind: ExprKind::Path(p), sp }))
                                }
                                _ => return Err(self.expected("const expression")),
                            },
                            _ => return Err(self.expected("const expression")),
                        }
                    } else {
                        None
                    };
                    GenericParam { name, kind: GenericParamKind::Const(ty, default), sp: self.sp_from(lo) }
                }
                _ => {
                    let name = self.expect_ident()?;
                    let b = if self.eat(T::Colon) { self.bounds(true)? } else { List::EMPTY };
                    let default = if self.eat(T::Eq) { Some(self.ty()?) } else { None };
                    GenericParam { name, kind: GenericParamKind::Type(b, default), sp: self.sp_from(lo) }
                }
            };
            self.spush(p);
            if !self.eat(T::Comma) {
                self.expect_gt()?;
                break;
            }
        }
        Ok(self.finish(m))
    }

    /// `'b + 'c`
    fn lifetime_bounds(&mut self) -> PResult<List<Bound>> {
        let m = self.mark::<Bound>();
        while self.is(T::Lifetime) {
            let t = self.bump();
            let s = self.ident_sym(t);
            self.spush(Bound::Lifetime(s));
            if !self.eat(T::Plus) {
                break;
            }
        }
        Ok(self.finish(m))
    }

    /// An optional `where` clause.
    pub(super) fn where_clause(&mut self) -> PResult<List<WherePred>> {
        if !self.eat(T::Where) {
            return Ok(List::EMPTY);
        }
        let m = self.mark::<WherePred>();
        loop {
            if matches!(self.kind(), T::OpenBrace | T::Semi | T::Eq | T::Eof) {
                break;
            }
            let lo = self.lo();
            if self.is(T::Lifetime) {
                let t = self.bump();
                let name = self.ident_sym(t);
                self.expect(T::Colon)?;
                let b = self.lifetime_bounds()?;
                let sp = self.sp_from(lo);
                self.spush(WherePred::Lifetime(name, b, sp));
            } else {
                let hr = if self.is(T::For) { self.for_lifetimes()? } else { List::EMPTY };
                let ty = self.ty()?;
                self.expect(T::Colon)?;
                let b = self.bounds(true)?;
                let sp = self.sp_from(lo);
                self.spush(WherePred::Bound(hr, ty, b, sp));
            }
            if !self.eat(T::Comma) {
                break;
            }
        }
        Ok(self.finish(m))
    }

    /// A generics entry, or None when there are no parameters and no
    /// where clause.
    pub(super) fn generics_id(&mut self, params: List<GenericParam>, preds: List<WherePred>) -> Option<GenericsId> {
        if params.is_empty() && preds.is_empty() {
            None
        } else {
            Some(self.ast.push(Generics { params, preds }))
        }
    }

    /// Generic parameters if the current token is `<`, then nothing else.
    pub(super) fn opt_generic_params(&mut self) -> PResult<List<GenericParam>> {
        if self.is(T::Lt) {
            self.generic_params()
        } else {
            Ok(List::EMPTY)
        }
    }

    pub(super) fn tok_sp(&self) -> Sp {
        sp_of(self.cur())
    }
}
