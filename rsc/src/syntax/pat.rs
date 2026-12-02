//! Patterns.

use super::ast::*;
use super::parse::{sp_of, Fail, PResult, Parser};
use super::token::T;

impl Parser {
    /// A pattern where or-patterns are allowed at the top (`match` arms,
    /// `let`, `if let`, `for`, inside parentheses), with an optional
    /// leading `|`.
    pub(super) fn pat_top(&mut self) -> PResult<PatId> {
        let lo = self.lo();
        if self.is(T::Or) {
            self.bump();
        }
        let first = self.pat()?;
        if !self.is(T::Or) {
            return Ok(first);
        }
        let m = self.mark::<PatId>();
        self.spush(first);
        while self.eat(T::Or) {
            let p = self.pat()?;
            self.spush(p);
        }
        let l = self.finish(m);
        Ok(self.mk_pat(PatKind::Or(l), lo))
    }

    fn mk_pat(&mut self, kind: PatKind, lo: u32) -> PatId {
        let sp = self.sp_from(lo);
        self.ast.push(Pat { kind, sp })
    }

    /// One pattern without a top-level `|` (closure and fn parameters).
    pub(super) fn pat(&mut self) -> PResult<PatId> {
        self.enter()?;
        let r = self.pat_inner();
        self.leave();
        r
    }

    fn pat_inner(&mut self) -> PResult<PatId> {
        let t = self.cur();
        let lo = t.lo;
        match t.kind {
            T::Underscore => {
                self.bump();
                Ok(self.mk_pat(PatKind::Wild, lo))
            }
            T::DotDot => {
                self.bump();
                if self.can_begin_range_end() {
                    let hi = self.range_end()?;
                    return Ok(self.mk_pat(PatKind::Range(None, Some(hi), RangeLimits::HalfOpen), lo));
                }
                Ok(self.mk_pat(PatKind::Rest, lo))
            }
            T::DotDotEq => {
                self.bump();
                let hi = self.range_end()?;
                Ok(self.mk_pat(PatKind::Range(None, Some(hi), RangeLimits::Closed), lo))
            }
            T::And | T::AndAnd => {
                self.eat_amp();
                let m = if self.eat(T::Mut) { Mutability::Mut } else { Mutability::Not };
                let p = self.pat()?;
                Ok(self.mk_pat(PatKind::Ref(m, p), lo))
            }
            T::OpenParen => {
                self.bump();
                if self.eat(T::CloseParen) {
                    return Ok(self.mk_pat(PatKind::Tuple(List::EMPTY), lo));
                }
                let first = self.pat_top()?;
                if self.eat(T::CloseParen) {
                    if let PatKind::Rest = self.ast[first].kind {
                        // `(..)` is a tuple pattern
                        let m = self.mark::<PatId>();
                        self.spush(first);
                        let l = self.finish(m);
                        return Ok(self.mk_pat(PatKind::Tuple(l), lo));
                    }
                    return Ok(self.mk_pat(PatKind::Paren(first), lo));
                }
                self.expect(T::Comma)?;
                let m = self.mark::<PatId>();
                self.spush(first);
                while !self.is(T::CloseParen) {
                    let p = self.pat_top()?;
                    self.spush(p);
                    if !self.eat(T::Comma) {
                        break;
                    }
                }
                self.expect(T::CloseParen)?;
                let l = self.finish(m);
                Ok(self.mk_pat(PatKind::Tuple(l), lo))
            }
            T::OpenBracket => {
                self.bump();
                let l = self.pat_list(T::CloseBracket)?;
                Ok(self.mk_pat(PatKind::Slice(l), lo))
            }
            T::Ref | T::Mut | T::Reserved => self.binding(lo),
            T::Minus => {
                let e = self.pat_lit()?;
                self.range_after(e, lo)
            }
            k if super::expr::is_lit_token(k) => {
                let e = self.pat_lit()?;
                self.range_after(e, lo)
            }
            T::Ident
                if !matches!(
                    self.peek_kind(1),
                    T::PathSep | T::OpenParen | T::OpenBrace | T::Not | T::DotDot | T::DotDotEq | T::DotDotDot
                ) =>
            {
                self.binding(lo)
            }
            T::Ident | T::SelfLower | T::SelfUpper | T::Super | T::Crate | T::PathSep | T::Lt | T::Shl => {
                let path = self.path_expr()?;
                match self.kind() {
                    T::Not if matches!(self.peek_kind(1), T::OpenParen | T::OpenBracket | T::OpenBrace) => {
                        let m = self.mac_call(path, lo)?;
                        Ok(self.mk_pat(PatKind::Macro(m), lo))
                    }
                    T::OpenParen => {
                        self.bump();
                        let l = self.pat_list(T::CloseParen)?;
                        Ok(self.mk_pat(PatKind::TupleStruct(path, l), lo))
                    }
                    T::OpenBrace => self.struct_pat(path, lo),
                    T::DotDot | T::DotDotEq | T::DotDotDot => {
                        let sp = self.sp_from(lo);
                        let e = self.ast.push(Expr { kind: ExprKind::Path(path), sp });
                        self.range_after(e, lo)
                    }
                    _ => Ok(self.mk_pat(PatKind::Path(path), lo)),
                }
            }
            _ => Err(self.expected("pattern")),
        }
    }

    /// `ref mut name @ sub`
    fn binding(&mut self, lo: u32) -> PResult<PatId> {
        let by_ref = self.eat(T::Ref);
        let mutbl = if self.eat(T::Mut) { Mutability::Mut } else { Mutability::Not };
        let name = self.expect_ident()?;
        let sub = if self.eat(T::At) { Some(self.pat()?) } else { None };
        Ok(self.mk_pat(PatKind::Ident { by_ref, mutbl, name, sub }, lo))
    }

    /// Comma-separated patterns up to and including `close`.
    fn pat_list(&mut self, close: T) -> PResult<List<PatId>> {
        let m = self.mark::<PatId>();
        while !self.is(close) {
            let p = self.pat_top()?;
            self.spush(p);
            if !self.eat(T::Comma) {
                break;
            }
        }
        self.expect(close)?;
        Ok(self.finish(m))
    }

    /// A literal, or `-` and a numeric literal, as an expression.
    fn pat_lit(&mut self) -> PResult<ExprId> {
        let lo = self.lo();
        if self.eat(T::Minus) {
            let t = self.cur();
            if t.kind != T::Int && t.kind != T::Float {
                return Err(self.expected("numeric literal"));
            }
            self.bump();
            let e = match self.lit_from_token(t) {
                Some(e) => e,
                None => return Err(Fail),
            };
            return Ok(self.mk(ExprKind::Unary(UnOp::Neg, e), lo));
        }
        let t = self.bump();
        match self.lit_from_token(t) {
            Some(e) => Ok(e),
            None => Err(Fail),
        }
    }

    fn can_begin_range_end(&mut self) -> bool {
        let k = self.kind();
        super::expr::is_lit_token(k)
            || matches!(k, T::Minus | T::Ident | T::SelfUpper | T::SelfLower | T::Super | T::Crate | T::PathSep | T::Lt)
    }

    fn range_end(&mut self) -> PResult<ExprId> {
        let k = self.kind();
        if k == T::Minus || super::expr::is_lit_token(k) {
            return self.pat_lit();
        }
        let lo = self.lo();
        let p = self.path_expr()?;
        Ok(self.mk(ExprKind::Path(p), lo))
    }

    /// After a literal or path `e`: a range pattern, or just the literal or
    /// path.
    fn range_after(&mut self, e: ExprId, lo: u32) -> PResult<PatId> {
        match self.kind() {
            T::DotDotEq | T::DotDotDot => {
                self.bump();
                let hi = self.range_end()?;
                Ok(self.mk_pat(PatKind::Range(Some(e), Some(hi), RangeLimits::Closed), lo))
            }
            T::DotDot => {
                self.bump();
                let hi = if self.can_begin_range_end() { Some(self.range_end()?) } else { None };
                Ok(self.mk_pat(PatKind::Range(Some(e), hi, RangeLimits::HalfOpen), lo))
            }
            _ => match self.ast[e].kind {
                ExprKind::Path(p) => Ok(self.mk_pat(PatKind::Path(p), lo)),
                _ => Ok(self.mk_pat(PatKind::Lit(e), lo)),
            },
        }
    }

    fn struct_pat(&mut self, path: PathId, lo: u32) -> PResult<PatId> {
        self.expect(T::OpenBrace)?;
        let m = self.mark::<FieldPat>();
        let mut rest = false;
        while !self.is(T::CloseBrace) {
            self.outer_attrs()?;
            if self.eat(T::DotDot) {
                rest = true;
                break;
            }
            let t = self.cur();
            let flo = t.lo;
            if (t.kind == T::Ident || t.kind == T::Int) && self.peek_kind(1) == T::Colon {
                self.bump();
                self.bump();
                let name = if t.kind == T::Int {
                    Member::Index(self.tuple_index(t)?)
                } else {
                    Member::Named(self.ident_sym(t))
                };
                let pat = self.pat_top()?;
                let sp = self.sp_from(flo);
                self.spush(FieldPat { name, pat, shorthand: false, sp });
            } else {
                // shorthand: `x`, `ref x`, `mut x`, `ref mut x`
                let pat = self.binding(flo)?;
                let name = match self.ast[pat].kind {
                    PatKind::Ident { name, .. } => name,
                    _ => return Err(Fail),
                };
                let sp = self.sp_from(flo);
                self.spush(FieldPat { name: Member::Named(name), pat, shorthand: true, sp });
            }
            if !self.eat(T::Comma) {
                break;
            }
        }
        if !self.is(T::CloseBrace) {
            let sp = sp_of(self.cur());
            if rest {
                self.error(sp, "`..` must be the last field of a struct pattern");
                return Err(Fail);
            }
        }
        self.expect(T::CloseBrace)?;
        let fields = self.finish(m);
        Ok(self.mk_pat(PatKind::Struct(path, fields, rest), lo))
    }
}
