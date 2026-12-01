//! Expressions (Pratt parsing over Rust's precedence table), blocks and
//! statements.

use super::ast::*;
use super::intern::sym;
use super::parse::{sp_of, Fail, PResult, Parser, R_NONE, R_NO_STRUCT, R_STMT};
use super::token::T;

// binding powers, low to high
const P_ASSIGN: u8 = 1;
const P_RANGE: u8 = 2;
const P_OR: u8 = 3;
const P_AND: u8 = 4;
const P_CMP: u8 = 5;
const P_BOR: u8 = 6;
const P_BXOR: u8 = 7;
const P_BAND: u8 = 8;
const P_SHIFT: u8 = 9;
const P_ADD: u8 = 10;
const P_MUL: u8 = 11;
const P_AS: u8 = 12;
const P_PREFIX: u8 = 13;

#[derive(Clone, Copy)]
enum Infix {
    Bin(BinOp),
    Assign,
    AssignOp(BinOp),
    Range(RangeLimits),
    As,
}

fn infix(k: T) -> Option<(u8, Infix)> {
    use BinOp::*;
    Some(match k {
        T::Eq => (P_ASSIGN, Infix::Assign),
        T::PlusEq => (P_ASSIGN, Infix::AssignOp(Add)),
        T::MinusEq => (P_ASSIGN, Infix::AssignOp(Sub)),
        T::StarEq => (P_ASSIGN, Infix::AssignOp(Mul)),
        T::SlashEq => (P_ASSIGN, Infix::AssignOp(Div)),
        T::PercentEq => (P_ASSIGN, Infix::AssignOp(Rem)),
        T::CaretEq => (P_ASSIGN, Infix::AssignOp(BitXor)),
        T::AndEq => (P_ASSIGN, Infix::AssignOp(BitAnd)),
        T::OrEq => (P_ASSIGN, Infix::AssignOp(BitOr)),
        T::ShlEq => (P_ASSIGN, Infix::AssignOp(Shl)),
        T::ShrEq => (P_ASSIGN, Infix::AssignOp(Shr)),
        T::DotDot => (P_RANGE, Infix::Range(RangeLimits::HalfOpen)),
        T::DotDotEq => (P_RANGE, Infix::Range(RangeLimits::Closed)),
        T::OrOr => (P_OR, Infix::Bin(Or)),
        T::AndAnd => (P_AND, Infix::Bin(And)),
        T::EqEq => (P_CMP, Infix::Bin(Eq)),
        T::Ne => (P_CMP, Infix::Bin(Ne)),
        T::Lt => (P_CMP, Infix::Bin(Lt)),
        T::Le => (P_CMP, Infix::Bin(Le)),
        T::Gt => (P_CMP, Infix::Bin(Gt)),
        T::Ge => (P_CMP, Infix::Bin(Ge)),
        T::Or => (P_BOR, Infix::Bin(BitOr)),
        T::Caret => (P_BXOR, Infix::Bin(BitXor)),
        T::And => (P_BAND, Infix::Bin(BitAnd)),
        T::Shl => (P_SHIFT, Infix::Bin(Shl)),
        T::Shr => (P_SHIFT, Infix::Bin(Shr)),
        T::Plus => (P_ADD, Infix::Bin(Add)),
        T::Minus => (P_ADD, Infix::Bin(Sub)),
        T::Star => (P_MUL, Infix::Bin(Mul)),
        T::Slash => (P_MUL, Infix::Bin(Div)),
        T::Percent => (P_MUL, Infix::Bin(Rem)),
        T::As => (P_AS, Infix::As),
        _ => return None,
    })
}

pub fn is_lit_token(k: T) -> bool {
    matches!(
        k,
        T::Int
            | T::Float
            | T::Char
            | T::Byte
            | T::Str
            | T::ByteStr
            | T::CStr
            | T::RawStr
            | T::RawByteStr
            | T::RawCStr
            | T::True
            | T::False
    )
}

impl Parser {
    pub(super) fn expr(&mut self) -> PResult<ExprId> {
        self.expr_bp(0, R_NONE)
    }

    pub(super) fn expr_r(&mut self, r: u8) -> PResult<ExprId> {
        self.expr_bp(0, r)
    }

    pub(super) fn mk(&mut self, kind: ExprKind, lo: u32) -> ExprId {
        let sp = self.sp_from(lo);
        self.ast.push(Expr { kind, sp })
    }

    /// Whether the current token can start an expression.
    pub(super) fn can_begin_expr(&mut self, r: u8) -> bool {
        match self.kind() {
            T::OpenBrace => r & R_NO_STRUCT == 0,
            T::Lifetime => self.peek_kind(1) == T::Colon,
            k => {
                is_lit_token(k)
                    || matches!(
                        k,
                        T::Ident
                            | T::OpenParen
                            | T::OpenBracket
                            | T::Not
                            | T::Minus
                            | T::Star
                            | T::And
                            | T::AndAnd
                            | T::Or
                            | T::OrOr
                            | T::DotDot
                            | T::DotDotEq
                            | T::Lt
                            | T::Shl
                            | T::PathSep
                            | T::Pound
                            | T::SelfLower
                            | T::SelfUpper
                            | T::Super
                            | T::Crate
                            | T::If
                            | T::Match
                            | T::Loop
                            | T::While
                            | T::For
                            | T::Unsafe
                            | T::Move
                            | T::Return
                            | T::Break
                            | T::Continue
                            | T::Let
                            | T::Const
                            | T::Async
                            | T::Underscore
                    )
            }
        }
    }

    pub(super) fn is_block_like(&self, e: ExprId) -> bool {
        match self.ast[e].kind {
            ExprKind::Block(..)
            | ExprKind::If(..)
            | ExprKind::Match(..)
            | ExprKind::Loop(..)
            | ExprKind::While(..)
            | ExprKind::For(..) => true,
            ExprKind::Macro(m) => self.ast[m].delim == Delim::Brace,
            _ => false,
        }
    }

    pub(super) fn expr_bp(&mut self, min: u8, r: u8) -> PResult<ExprId> {
        self.enter()?;
        let x = self.expr_bp_inner(min, r);
        self.leave();
        x
    }

    fn expr_bp_inner(&mut self, min: u8, r: u8) -> PResult<ExprId> {
        let lo = self.lo();
        let ns = r & R_NO_STRUCT;
        let mut lhs = if self.is(T::DotDot) || self.is(T::DotDotEq) {
            let limits = if self.bump().kind == T::DotDot { RangeLimits::HalfOpen } else { RangeLimits::Closed };
            let hi = if self.can_begin_expr(ns) { Some(self.expr_bp(P_RANGE + 1, ns)?) } else { None };
            if hi.is_none() && limits == RangeLimits::Closed {
                let sp = self.sp_from(lo);
                self.error(sp, "inclusive range with no end");
                return Err(Fail);
            }
            return Ok(self.mk(ExprKind::Range(None, hi, limits), lo));
        } else {
            self.prefix(r)?
        };
        if r & R_STMT != 0 && self.is_block_like(lhs) {
            return Ok(lhs);
        }
        loop {
            let (p, op) = match infix(self.kind()) {
                Some(x) => x,
                None => break,
            };
            if p < min {
                break;
            }
            match op {
                Infix::As => {
                    self.bump();
                    let ty = self.ty_no_plus()?;
                    lhs = self.mk(ExprKind::Cast(lhs, ty), lo);
                }
                Infix::Range(limits) => {
                    self.bump();
                    let hi = if self.can_begin_expr(ns) { Some(self.expr_bp(P_RANGE + 1, ns)?) } else { None };
                    if hi.is_none() && limits == RangeLimits::Closed {
                        let sp = self.sp_from(lo);
                        self.error(sp, "inclusive range with no end");
                        return Err(Fail);
                    }
                    lhs = self.mk(ExprKind::Range(Some(lhs), hi, limits), lo);
                    if self.is(T::DotDot) || self.is(T::DotDotEq) {
                        let sp = sp_of(self.cur());
                        self.error(sp, "range operators cannot be chained");
                        return Err(Fail);
                    }
                }
                Infix::Assign => {
                    self.bump();
                    let rhs = self.expr_bp(P_ASSIGN, ns)?;
                    lhs = self.mk(ExprKind::Assign(lhs, rhs), lo);
                }
                Infix::AssignOp(b) => {
                    self.bump();
                    let rhs = self.expr_bp(P_ASSIGN, ns)?;
                    lhs = self.mk(ExprKind::AssignOp(b, lhs, rhs), lo);
                }
                Infix::Bin(b) => {
                    self.bump();
                    let rhs = self.expr_bp(p + 1, ns)?;
                    lhs = self.mk(ExprKind::Binary(b, lhs, rhs), lo);
                    if p == P_CMP {
                        if let Some((P_CMP, _)) = infix(self.kind()) {
                            let sp = sp_of(self.cur());
                            self.error(sp, "comparison operators cannot be chained");
                            return Err(Fail);
                        }
                    }
                }
            }
        }
        Ok(lhs)
    }

    /// Unary operators, then a primary expression with its postfix
    /// operators.
    fn prefix(&mut self, r: u8) -> PResult<ExprId> {
        let lo = self.lo();
        let ns = r & R_NO_STRUCT;
        let op = match self.kind() {
            T::Minus => UnOp::Neg,
            T::Not => UnOp::Not,
            T::Star => UnOp::Deref,
            T::And | T::AndAnd => {
                self.eat_amp();
                let t = self.cur();
                if t.kind == T::Ident && !t.raw && self.text(t) == b"raw" && matches!(self.peek_kind(1), T::Mut | T::Const) {
                    self.bump();
                    let m = if self.bump().kind == T::Mut { Mutability::Mut } else { Mutability::Not };
                    let e = self.expr_bp(P_PREFIX, ns)?;
                    return Ok(self.mk(ExprKind::RawRef(m, e), lo));
                }
                let m = if self.eat(T::Mut) { Mutability::Mut } else { Mutability::Not };
                let e = self.expr_bp(P_PREFIX, ns)?;
                return Ok(self.mk(ExprKind::Ref(m, e), lo));
            }
            T::Pound if self.peek_kind(1) == T::OpenBracket => {
                // attributes on an expression: kept beside it
                let attrs = self.outer_attrs()?;
                let e = self.prefix(r)?;
                if !attrs.is_empty() {
                    self.ast.expr_attrs.push((e, attrs));
                }
                return Ok(e);
            }
            _ => {
                let e = self.primary(r)?;
                return self.postfix(e, lo, r);
            }
        };
        self.bump();
        let e = self.expr_bp(P_PREFIX, ns)?;
        Ok(self.mk(ExprKind::Unary(op, e), lo))
    }

    fn postfix(&mut self, mut e: ExprId, lo: u32, r: u8) -> PResult<ExprId> {
        loop {
            match self.kind() {
                T::Question => {
                    self.bump();
                    e = self.mk(ExprKind::Try(e), lo);
                }
                T::Dot => {
                    self.bump();
                    e = self.dot(e, lo)?;
                }
                T::OpenParen => {
                    if r & R_STMT != 0 && self.is_block_like(e) {
                        break;
                    }
                    self.bump();
                    let args = self.expr_list(T::CloseParen)?;
                    e = self.mk(ExprKind::Call(e, args), lo);
                }
                T::OpenBracket => {
                    if r & R_STMT != 0 && self.is_block_like(e) {
                        break;
                    }
                    self.bump();
                    let i = self.expr()?;
                    self.expect(T::CloseBracket)?;
                    e = self.mk(ExprKind::Index(e, i), lo);
                }
                _ => break,
            }
        }
        Ok(e)
    }

    /// After `.`: a field, a tuple index, a method call or `.await`.
    fn dot(&mut self, e: ExprId, lo: u32) -> PResult<ExprId> {
        let t = self.cur();
        match t.kind {
            T::Ident => {
                self.bump();
                let name = self.ident_sym(t);
                let mut generic = None;
                if self.is(T::PathSep) {
                    self.bump();
                    if !self.is(T::Lt) {
                        return Err(self.expected("`<`"));
                    }
                    generic = Some(self.angle_args()?);
                }
                if self.is(T::OpenParen) {
                    self.bump();
                    let args = self.expr_list(T::CloseParen)?;
                    let mc = self.ast.push(MethodCall { recv: e, name, name_sp: sp_of(t), args_generic: generic, args });
                    return Ok(self.mk(ExprKind::MethodCall(mc), lo));
                }
                if generic.is_some() {
                    return Err(self.expected("`(`"));
                }
                Ok(self.mk(ExprKind::Field(e, Member::Named(name)), lo))
            }
            T::Await => {
                self.bump();
                Ok(self.mk(ExprKind::Await(e), lo))
            }
            T::Int => {
                self.bump();
                let n = self.tuple_index(t)?;
                Ok(self.mk(ExprKind::Field(e, Member::Index(n)), lo))
            }
            T::Float => {
                // `x.0.1` lexes as `x` `.` `0.1`
                self.bump();
                let text = self.text(t);
                let mut a: u32 = 0;
                let mut b: u32 = 0;
                let mut seen_dot = false;
                let mut ok = t.suffix_len == 0 && !text.is_empty() && text[text.len() - 1] != b'.';
                for &c in text {
                    if c == b'.' && !seen_dot {
                        seen_dot = true;
                    } else if c.is_ascii_digit() {
                        let d = (c - b'0') as u32;
                        if seen_dot {
                            b = b.saturating_mul(10).saturating_add(d);
                        } else {
                            a = a.saturating_mul(10).saturating_add(d);
                        }
                    } else {
                        ok = false;
                    }
                }
                if !ok {
                    self.error(sp_of(t), "invalid tuple index");
                    return Err(Fail);
                }
                let inner = self.ast.push(Expr {
                    kind: ExprKind::Field(e, Member::Index(a)),
                    sp: Sp { lo, hi: t.lo + text_dot(text) },
                });
                Ok(self.mk(ExprKind::Field(inner, Member::Index(b)), lo))
            }
            _ => Err(self.expected("field name or method")),
        }
    }

    pub(super) fn tuple_index(&mut self, t: super::token::Token) -> PResult<u32> {
        let text = self.text(t);
        let mut n: u32 = 0;
        let mut ok = t.suffix_len == 0;
        for &c in text {
            if c.is_ascii_digit() {
                n = n.saturating_mul(10).saturating_add((c - b'0') as u32);
            } else {
                ok = false;
            }
        }
        if !ok {
            self.error(sp_of(t), "invalid tuple index");
            return Err(Fail);
        }
        Ok(n)
    }

    /// Comma-separated expressions up to and including `close`.
    pub(super) fn expr_list(&mut self, close: T) -> PResult<List<ExprId>> {
        let m = self.mark::<ExprId>();
        while !self.is(close) {
            let e = self.expr()?;
            self.spush(e);
            if !self.eat(T::Comma) {
                break;
            }
        }
        self.expect(close)?;
        Ok(self.finish(m))
    }

    fn primary(&mut self, r: u8) -> PResult<ExprId> {
        let t = self.cur();
        let lo = t.lo;
        let ns = r & R_NO_STRUCT;
        match t.kind {
            k if is_lit_token(k) => {
                self.bump();
                match self.lit_from_token(t) {
                    Some(e) => Ok(e),
                    None => Err(Fail),
                }
            }
            T::OpenParen => {
                self.bump();
                if self.eat(T::CloseParen) {
                    return Ok(self.mk(ExprKind::Tuple(List::EMPTY), lo));
                }
                let first = self.expr()?;
                if self.eat(T::CloseParen) {
                    // As rustc's HIR lowering: the expression inside takes
                    // the parens' span (the outermost, through nested
                    // parens), which panic locations report. A literal
                    // keeps its own: sema reads its text from it, and it
                    // never panics.
                    let id = self.mk(ExprKind::Paren(first), lo);
                    let sp = self.ast[id].sp;
                    let mut x = first;
                    loop {
                        match self.ast[x].kind {
                            ExprKind::Lit(_) => break,
                            ExprKind::Paren(y) => {
                                self.ast.exprs[x.index()].sp = sp;
                                x = y;
                            }
                            _ => {
                                self.ast.exprs[x.index()].sp = sp;
                                break;
                            }
                        }
                    }
                    return Ok(id);
                }
                self.expect(T::Comma)?;
                let m = self.mark::<ExprId>();
                self.spush(first);
                while !self.is(T::CloseParen) {
                    let e = self.expr()?;
                    self.spush(e);
                    if !self.eat(T::Comma) {
                        break;
                    }
                }
                self.expect(T::CloseParen)?;
                let l = self.finish(m);
                Ok(self.mk(ExprKind::Tuple(l), lo))
            }
            T::OpenBracket => {
                self.bump();
                if self.eat(T::CloseBracket) {
                    return Ok(self.mk(ExprKind::Array(List::EMPTY), lo));
                }
                let first = self.expr()?;
                if self.eat(T::Semi) {
                    let n = self.expr()?;
                    self.expect(T::CloseBracket)?;
                    return Ok(self.mk(ExprKind::Repeat(first, n), lo));
                }
                let m = self.mark::<ExprId>();
                self.spush(first);
                while self.eat(T::Comma) {
                    if self.is(T::CloseBracket) {
                        break;
                    }
                    let e = self.expr()?;
                    self.spush(e);
                }
                self.expect(T::CloseBracket)?;
                let l = self.finish(m);
                Ok(self.mk(ExprKind::Array(l), lo))
            }
            T::OpenBrace => self.block_expr(BlockKind::Normal, None, lo),
            T::Unsafe if self.peek_kind(1) == T::OpenBrace => {
                self.bump();
                self.block_expr(BlockKind::Unsafe, None, lo)
            }
            T::Const if self.peek_kind(1) == T::OpenBrace => {
                self.bump();
                self.block_expr(BlockKind::Const, None, lo)
            }
            T::Async if self.peek_kind(1) == T::OpenBrace => {
                self.bump();
                self.block_expr(BlockKind::Async, None, lo)
            }
            T::Async if self.peek_kind(1) == T::Move && self.peek_kind(2) == T::OpenBrace => {
                self.bump();
                self.bump();
                self.block_expr(BlockKind::Async, None, lo)
            }
            T::If => self.if_expr(),
            T::Match => self.match_expr(),
            T::Loop | T::While | T::For => self.loop_expr(None, lo),
            T::Lifetime if self.peek_kind(1) == T::Colon => {
                self.bump();
                self.bump();
                let label = self.ident_sym(t);
                match self.kind() {
                    T::Loop | T::While | T::For => self.loop_expr(Some(label), lo),
                    T::OpenBrace => self.block_expr(BlockKind::Normal, Some(label), lo),
                    _ => Err(self.expected("`loop`, `while`, `for` or a block after a label")),
                }
            }
            T::Let => {
                self.bump();
                let pat = self.pat_top()?;
                self.expect(T::Eq)?;
                let e = self.expr_bp(P_CMP, ns | R_NO_STRUCT & r)?;
                Ok(self.mk(ExprKind::Let(pat, e), lo))
            }
            T::Return => {
                self.bump();
                let v = if self.can_begin_expr(ns) { Some(self.expr_bp(0, ns)?) } else { None };
                Ok(self.mk(ExprKind::Return(v), lo))
            }
            T::Break => {
                self.bump();
                let label = if self.is(T::Lifetime) {
                    let l = self.bump();
                    Some(self.ident_sym(l))
                } else {
                    None
                };
                let v = if self.can_begin_expr(ns) { Some(self.expr_bp(0, ns)?) } else { None };
                Ok(self.mk(ExprKind::Break(label, v), lo))
            }
            T::Continue => {
                self.bump();
                let label = if self.is(T::Lifetime) {
                    let l = self.bump();
                    Some(self.ident_sym(l))
                } else {
                    None
                };
                Ok(self.mk(ExprKind::Continue(label), lo))
            }
            T::Or | T::OrOr | T::Move => self.closure(r),
            T::Ident | T::SelfLower | T::SelfUpper | T::Super | T::Crate | T::PathSep | T::Lt | T::Shl => {
                let path = self.path_expr()?;
                if self.is(T::Not) && matches!(self.peek_kind(1), T::OpenParen | T::OpenBracket | T::OpenBrace) {
                    let m = self.mac_call(path, lo)?;
                    // G168: `cfg!(pred)` is a bool, folded as `#[cfg]` is
                    if let Some(b) = self.cfg_macro(path, m) {
                        return Ok(self.mk(ExprKind::Lit(Lit { kind: LitKind::Bool(b), suffix: Suffix::None }), lo));
                    }
                    return Ok(self.mk(ExprKind::Macro(m), lo));
                }
                if self.is(T::OpenBrace) && ns == 0 {
                    return self.struct_lit(path, lo);
                }
                Ok(self.mk(ExprKind::Path(path), lo))
            }
            T::Underscore => {
                // `_ = e` (destructuring assignment): a path named `_`
                self.bump();
                let path = self.single_seg_path(sym::UNDERSCORE, sp_of(t));
                Ok(self.mk(ExprKind::Path(path), lo))
            }
            T::Reserved => {
                self.bump();
                self.error(sp_of(t), "reserved keyword");
                Err(Fail)
            }
            _ => Err(self.expected("expression")),
        }
    }

    pub(super) fn single_seg_path(&mut self, name: super::intern::Sym, sp: Sp) -> PathId {
        let m = self.mark::<PathSeg>();
        self.spush(PathSeg { name, args: None, sp });
        let segs = self.finish(m);
        self.ast.push(Path { segs, qself: None, qpos: 0, global: false })
    }

    fn struct_lit(&mut self, path: PathId, lo: u32) -> PResult<ExprId> {
        self.expect(T::OpenBrace)?;
        let m = self.mark::<FieldInit>();
        let mut base = None;
        while !self.is(T::CloseBrace) {
            let attrs = self.outer_attrs()?;
            if self.eat(T::DotDot) {
                if !self.is(T::CloseBrace) {
                    base = Some(self.expr()?);
                }
                break;
            }
            let t = self.cur();
            let name = match t.kind {
                T::Ident => {
                    self.bump();
                    Member::Named(self.ident_sym(t))
                }
                T::Int => {
                    self.bump();
                    Member::Index(self.tuple_index(t)?)
                }
                _ => return Err(self.expected("field name")),
            };
            let (expr, shorthand) = if self.eat(T::Colon) {
                (self.expr()?, false)
            } else {
                let n = match name {
                    Member::Named(n) => n,
                    Member::Index(_) => return Err(self.expected("`:`")),
                };
                let p = self.single_seg_path(n, sp_of(t));
                (self.ast.push(Expr { kind: ExprKind::Path(p), sp: sp_of(t) }), true)
            };
            let sp = self.sp_from(t.lo);
            self.spush(FieldInit { attrs, name, expr, shorthand, sp });
            if !self.eat(T::Comma) {
                break;
            }
        }
        self.expect(T::CloseBrace)?;
        let fields = self.finish(m);
        Ok(self.mk(ExprKind::Struct(path, fields, base), lo))
    }

    fn closure(&mut self, r: u8) -> PResult<ExprId> {
        let lo = self.lo();
        let is_move = self.eat(T::Move);
        let m = self.mark::<ClosureParam>();
        if !self.eat(T::OrOr) {
            if !self.eat_or() {
                return Err(self.expected("`|`"));
            }
            while !self.is(T::Or) {
                self.outer_attrs()?;
                let pat = self.pat()?;
                let ty = if self.eat(T::Colon) { Some(self.ty_no_plus()?) } else { None };
                self.spush(ClosureParam { pat, ty });
                if !self.eat(T::Comma) {
                    break;
                }
            }
            if !self.eat_or() {
                return Err(self.expected("`|`"));
            }
        }
        let params = self.finish(m);
        let (ret, body) = if self.eat(T::RArrow) {
            let ret = self.ty_no_plus()?;
            if !self.is(T::OpenBrace) {
                return Err(self.expected("`{`"));
            }
            let blo = self.lo();
            (Some(ret), self.block_expr(BlockKind::Normal, None, blo)?)
        } else {
            (None, self.expr_bp(0, r & R_NO_STRUCT)?)
        };
        let c = self.ast.push(Closure { is_move, params, ret, body });
        Ok(self.mk(ExprKind::Closure(c), lo))
    }

    /// `if c {} else if d {} else {}`, built without recursion so a long
    /// `else if` chain doesn't use stack.
    fn if_expr(&mut self) -> PResult<ExprId> {
        let base = self.if_chain.len();
        let r = self.if_chain_inner(base);
        if r.is_err() {
            self.if_chain.truncate(base);
        }
        r
    }

    fn if_chain_inner(&mut self, base: usize) -> PResult<ExprId> {
        let mut els = None;
        loop {
            let lo = self.lo();
            self.expect(T::If)?;
            let cond = self.expr_r(R_NO_STRUCT)?;
            if !self.is(T::OpenBrace) {
                return Err(self.expected("`{`"));
            }
            let then = self.block(BlockKind::Normal)?;
            self.if_chain.push((lo, cond, then));
            if self.eat(T::Else) {
                if self.is(T::If) {
                    continue;
                }
                if !self.is(T::OpenBrace) {
                    return Err(self.expected("`{` or `if`"));
                }
                let blo = self.lo();
                els = Some(self.block_expr(BlockKind::Normal, None, blo)?);
            }
            break;
        }
        while self.if_chain.len() > base {
            let (lo, cond, then) = self.if_chain.pop().unwrap_or((0, cond_dummy(), then_dummy()));
            els = Some(self.mk(ExprKind::If(cond, then, els), lo));
        }
        match els {
            Some(e) => Ok(e),
            None => Err(Fail),
        }
    }

    fn match_expr(&mut self) -> PResult<ExprId> {
        let lo = self.lo();
        self.bump();
        let scrut = self.expr_r(R_NO_STRUCT)?;
        self.expect(T::OpenBrace)?;
        self.inner_attrs()?;
        let m = self.mark::<Arm>();
        while !self.is(T::CloseBrace) {
            let alo = self.lo();
            let attrs = self.outer_attrs()?;
            let pat = self.pat_top()?;
            let guard = if self.eat(T::If) { Some(self.expr()?) } else { None };
            self.expect(T::FatArrow)?;
            let body = self.expr_bp(0, R_STMT)?;
            let sp = self.sp_from(alo);
            self.spush(Arm { attrs, pat, guard, body, sp });
            if !self.eat(T::Comma) && !self.is(T::CloseBrace) && !self.is_block_like(body) {
                return Err(self.expected("`,` or `}`"));
            }
        }
        self.expect(T::CloseBrace)?;
        let arms = self.finish(m);
        Ok(self.mk(ExprKind::Match(scrut, arms), lo))
    }

    fn loop_expr(&mut self, label: Option<super::intern::Sym>, lo: u32) -> PResult<ExprId> {
        match self.bump().kind {
            T::Loop => {
                let b = self.block_checked()?;
                Ok(self.mk(ExprKind::Loop(b, label), lo))
            }
            T::While => {
                let cond = self.expr_r(R_NO_STRUCT)?;
                let b = self.block_checked()?;
                Ok(self.mk(ExprKind::While(cond, b, label), lo))
            }
            _ => {
                let pat = self.pat_top()?;
                self.expect(T::In)?;
                let iter = self.expr_r(R_NO_STRUCT)?;
                let b = self.block_checked()?;
                Ok(self.mk(ExprKind::For(pat, iter, b, label), lo))
            }
        }
    }

    fn block_checked(&mut self) -> PResult<BlockId> {
        if !self.is(T::OpenBrace) {
            return Err(self.expected("`{`"));
        }
        self.block(BlockKind::Normal)
    }

    pub(super) fn block_expr(&mut self, kind: BlockKind, label: Option<super::intern::Sym>, lo: u32) -> PResult<ExprId> {
        let b = self.block(kind)?;
        Ok(self.mk(ExprKind::Block(b, label), lo))
    }

    /// At `{`: a block, with recovery at each statement.
    pub(super) fn block(&mut self, kind: BlockKind) -> PResult<BlockId> {
        self.enter()?;
        let r = self.block_inner(kind);
        self.leave();
        r
    }

    fn block_inner(&mut self, kind: BlockKind) -> PResult<BlockId> {
        let lo = self.lo();
        self.expect(T::OpenBrace)?;
        let attrs = self.inner_attrs()?;
        let m = self.mark::<StmtId>();
        let mut tail = None;
        loop {
            if self.is(T::CloseBrace) || self.is(T::Eof) {
                break;
            }
            let slo = self.lo();
            let level = self.braces;
            let start = self.ntok;
            let save = self.save();
            match self.stmt(&mut tail) {
                Ok(Some(s)) => {
                    self.unsave(save);
                    // (G83: a statement, or an item in it, cfg'd out)
                    let keep = match self.ast[s].kind {
                        StmtKind::Item(it) => self.cfg_on(self.ast[it].attrs),
                        _ => self.cfg_on(self.ast[s].attrs),
                    };
                    if keep {
                        self.spush(s);
                    }
                }
                Ok(None) => {
                    self.unsave(save);
                }
                Err(_) => {
                    self.restore(save);
                    tail = None;
                    self.recover_stmt(level, start);
                    let sp = self.sp_from(slo);
                    let s = self.ast.push(Stmt { kind: StmtKind::Err, attrs: List::EMPTY, sp });
                    self.spush(s);
                }
            }
        }
        let stmts = self.finish(m);
        self.expect(T::CloseBrace)?;
        let sp = self.sp_from(lo);
        Ok(self.ast.push(Block { kind, attrs, stmts, tail, sp }))
    }

    /// One statement. A final expression without `;` goes to `tail`
    /// instead (and the result is None).
    fn stmt(&mut self, tail: &mut Option<ExprId>) -> PResult<Option<StmtId>> {
        let lo = self.lo();
        if self.eat(T::Semi) {
            let sp = self.sp_from(lo);
            return Ok(Some(self.ast.push(Stmt { kind: StmtKind::Empty, attrs: List::EMPTY, sp })));
        }
        let attrs = self.outer_attrs()?;
        if self.is(T::Let) {
            self.bump();
            let pat = self.pat_top()?;
            let ty = if self.eat(T::Colon) { Some(self.ty()?) } else { None };
            let mut init = None;
            let mut els = None;
            if self.eat(T::Eq) {
                init = Some(self.expr()?);
                if self.eat(T::Else) {
                    if !self.is(T::OpenBrace) {
                        return Err(self.expected("`{`"));
                    }
                    els = Some(self.block(BlockKind::Normal)?);
                }
            }
            self.expect_semi()?;
            let sp = self.sp_from(lo);
            return Ok(Some(self.ast.push(Stmt { kind: StmtKind::Let(pat, ty, init, els), attrs, sp })));
        }
        if self.is_item_start() {
            let it = self.item(attrs, lo)?;
            let sp = self.sp_from(lo);
            return Ok(Some(self.ast.push(Stmt { kind: StmtKind::Item(it), attrs: List::EMPTY, sp })));
        }
        if self.is(T::CloseBrace) && !attrs.is_empty() {
            return Err(self.expected("statement after outer attribute"));
        }
        let e = self.expr_r(R_STMT)?;
        let kind = if self.eat(T::Semi) {
            StmtKind::Semi(e)
        } else if self.is(T::CloseBrace) {
            // the tail's attributes, kept beside it
            if !attrs.is_empty() {
                self.ast.expr_attrs.push((e, attrs));
            }
            *tail = Some(e);
            return Ok(None);
        } else if self.is_block_like(e) {
            StmtKind::Expr(e)
        } else if self.is(T::Let) || self.is_item_start() {
            self.expect_semi()?;
            StmtKind::Semi(e)
        } else {
            return Err(self.expected("`;` or `}`"));
        };
        let sp = self.sp_from(lo);
        Ok(Some(self.ast.push(Stmt { kind, attrs, sp })))
    }
}

impl Parser {
    /// The `;` that ends a statement. When it is missing before `let` or an
    /// item, the error is reported and parsing goes on as if it were there.
    fn expect_semi(&mut self) -> PResult<()> {
        if self.eat(T::Semi) {
            return Ok(());
        }
        if self.is(T::Let) || self.is_item_start() {
            self.expected("`;`");
            self.resync();
            return Ok(());
        }
        Err(self.expected("`;`"))
    }
}

/// The offset of the `.` in a `0.1` token.
fn text_dot(text: &[u8]) -> u32 {
    let mut i = 0;
    while i < text.len() && text[i] != b'.' {
        i += 1;
    }
    i as u32
}

fn cond_dummy() -> ExprId {
    ExprId::new(0)
}

fn then_dummy() -> BlockId {
    BlockId::new(0)
}
