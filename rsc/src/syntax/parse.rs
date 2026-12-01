//! The parser's core: the token window, errors and recovery, list
//! building, attributes and macro calls. The grammar is in `expr.rs`,
//! `pat.rs`, `ty.rs` and `item.rs`, all `impl Parser`.
//!
//! The parser owns everything it works on (the lexer with its source, the
//! arena, the interner, the diagnostics); the entry points in `mod.rs`
//! move them in and out, so no struct here borrows anything.
//!
//! Errors: a grammar function returns `Err(Fail)` after reporting a
//! diagnostic, and the failure propagates with `?` to the enclosing
//! statement or item, which skips to a recovery point and goes on. Only
//! the first error before a recovery point is reported.

use alloc::string::String;
use alloc::vec::Vec;

use super::ast::*;
use super::intern::{sym, Interner, Sym};
use super::lexer::{delim_step, Lexer};
use super::token::{describe, Token, T};
use crate::diag::{Diag, FileId, Level, Span};

pub struct Fail;
pub type PResult<T> = Result<T, Fail>;

/// The nesting limit of expressions, patterns, types, blocks and items:
/// deeper input gets a diagnostic instead of overflowing the board's 64 KiB
/// stack (link-arm.x). A nested block is two levels and costs about 1 KiB of
/// stack through every pass (armrun -atrans: 62 nested blocks took 75 KiB), so
/// 64 levels; a nested closure costs more (G179). The host's stack is
/// megabytes: 256 levels there, as before (rustc's tests nest 96 closures).
#[cfg(feature = "board")]
pub const MAX_DEPTH: u32 = 64;
#[cfg(not(feature = "board"))]
pub const MAX_DEPTH: u32 = 256;

/// Expression restrictions.
pub const R_NONE: u8 = 0;
/// No struct literal at the top level: the condition of `if` and `while`,
/// the scrutinee of `match`, the iterator of `for`.
pub const R_NO_STRUCT: u8 = 1;
/// A statement: a block-like expression (`if`, `match`, a block, a loop)
/// ends the expression unless `.` or `?` follows.
pub const R_STMT: u8 = 2;

const RING: usize = 4;

pub struct Parser {
    pub(super) lx: Lexer,
    buf: [Token; RING],
    head: usize,
    n: usize,
    pub(super) prev_hi: u32,
    pub ast: Ast,
    /// scratch vectors: a list's elements are pushed here while it is
    /// parsed (lists nest), then moved into `ast` in one piece
    pub(super) sc: Ast,
    pub sy: Interner,
    pub diags: Vec<Diag>,
    pub(super) file: FileId,
    depth: u32,
    suppress: bool,
    /// when > 0, consumed tokens are copied into `ast.tokens`
    rec: u32,
    /// `{` consumed minus `}` consumed: recovery skips back to the level
    /// where the broken statement or item started
    pub(super) braces: u32,
    /// tokens consumed, to check that recovery makes progress
    pub(super) ntok: u32,
    /// scratch marks saved at statement and item starts
    marks: Vec<u32>,
    pub(super) if_chain: Vec<(u32, ExprId, BlockId)>,
    delims: Vec<T>,
    /// G83: drop items and statements whose `#[cfg]` is false (sema's
    /// parses; not `parse_file`'s, which prints the source back).
    pub(super) strip_cfg: bool,
}

impl Parser {
    pub fn new(lx: Lexer, file: FileId, ast: Ast, sy: Interner) -> Parser {
        let mut p = Parser {
            lx,
            buf: [Token::eof(0); RING],
            head: 0,
            n: 0,
            prev_hi: 0,
            ast,
            sc: Ast::new(),
            sy,
            diags: Vec::new(),
            file,
            depth: 0,
            suppress: false,
            rec: 0,
            braces: 0,
            ntok: 0,
            marks: Vec::new(),
            if_chain: Vec::new(),
            delims: Vec::new(),
            strip_cfg: false,
        };
        p.fill(0);
        p.prev_hi = p.buf[0].lo;
        p
    }

    /// Hands back the arena, the interner, the source and every
    /// diagnostic (lexical ones included), sorted by position.
    pub fn into_parts(self) -> (Ast, Interner, Vec<u8>, Vec<Diag>) {
        let mut diags = self.diags;
        let lx = self.lx;
        for d in lx.diags.iter() {
            diags.push(d.clone());
        }
        super::sort_diags(&mut diags);
        (self.ast, self.sy, lx.into_src(), diags)
    }

    // ------------------------------------------------------------ tokens

    fn fill(&mut self, k: usize) {
        while self.n <= k {
            let t = self.lx.next();
            self.buf[(self.head + self.n) % RING] = t;
            self.n += 1;
        }
    }

    #[inline]
    pub(super) fn cur(&self) -> Token {
        self.buf[self.head]
    }

    #[inline]
    pub(super) fn kind(&self) -> T {
        self.buf[self.head].kind
    }

    #[inline]
    pub(super) fn is(&self, k: T) -> bool {
        self.buf[self.head].kind == k
    }

    /// The token `k` places ahead (k < 4).
    pub(super) fn peek(&mut self, k: usize) -> Token {
        self.fill(k);
        self.buf[(self.head + k) % RING]
    }

    pub(super) fn peek_kind(&mut self, k: usize) -> T {
        self.peek(k).kind
    }

    pub(super) fn bump(&mut self) -> Token {
        let t = self.buf[self.head];
        if t.kind == T::Eof {
            return t;
        }
        if self.rec > 0 {
            self.ast.tokens.push(t);
        }
        self.ntok = self.ntok.wrapping_add(1);
        match t.kind {
            T::OpenBrace => self.braces += 1,
            T::CloseBrace => self.braces = self.braces.saturating_sub(1),
            _ => {}
        }
        self.prev_hi = t.hi;
        self.head = (self.head + 1) % RING;
        self.n -= 1;
        self.fill(0);
        t
    }

    pub(super) fn eat(&mut self, k: T) -> bool {
        if self.is(k) {
            self.bump();
            true
        } else {
            false
        }
    }

    pub(super) fn expect(&mut self, k: T) -> PResult<Token> {
        if self.is(k) {
            Ok(self.bump())
        } else {
            Err(self.expected(describe(k)))
        }
    }

    /// Consumes the first character of the current token when it is the
    /// glued form of `want` (`>>` for `>`, `&&` for `&`, ...), leaving the
    /// rest as the current token.
    fn split_first(&mut self, want: T, rest: T) -> Token {
        let t = self.buf[self.head];
        let first = Token { lo: t.lo, hi: t.lo + 1, kind: want, suffix_len: 0, raw: false };
        if self.rec > 0 {
            self.ast.tokens.push(first);
        }
        self.prev_hi = first.hi;
        self.buf[self.head] = Token { lo: t.lo + 1, hi: t.hi, kind: rest, suffix_len: 0, raw: false };
        first
    }

    /// Eats a `>`, splitting `>>`, `>=` and `>>=`.
    pub(super) fn eat_gt(&mut self) -> bool {
        match self.kind() {
            T::Gt => {
                self.bump();
            }
            T::Shr => {
                self.split_first(T::Gt, T::Gt);
            }
            T::Ge => {
                self.split_first(T::Gt, T::Eq);
            }
            T::ShrEq => {
                self.split_first(T::Gt, T::Ge);
            }
            _ => return false,
        }
        true
    }

    pub(super) fn expect_gt(&mut self) -> PResult<()> {
        if self.eat_gt() {
            Ok(())
        } else {
            Err(self.expected("`>`"))
        }
    }

    /// Eats a `<`, splitting `<<`, `<=` and `<<=`.
    pub(super) fn eat_lt(&mut self) -> bool {
        match self.kind() {
            T::Lt => {
                self.bump();
            }
            T::Shl => {
                self.split_first(T::Lt, T::Lt);
            }
            T::Le => {
                self.split_first(T::Lt, T::Eq);
            }
            T::ShlEq => {
                self.split_first(T::Lt, T::Le);
            }
            _ => return false,
        }
        true
    }

    /// Eats a `&`, splitting `&&`.
    pub(super) fn eat_amp(&mut self) -> bool {
        match self.kind() {
            T::And => {
                self.bump();
            }
            T::AndAnd => {
                self.split_first(T::And, T::And);
            }
            _ => return false,
        }
        true
    }

    /// Eats a `|`, splitting `||`.
    pub(super) fn eat_or(&mut self) -> bool {
        match self.kind() {
            T::Or => {
                self.bump();
            }
            T::OrOr => {
                self.split_first(T::Or, T::Or);
            }
            _ => return false,
        }
        true
    }

    pub(super) fn text(&self, t: Token) -> &[u8] {
        self.lx.text(t.lo, t.hi)
    }

    /// The symbol of an identifier token (`r#` dropped).
    pub(super) fn ident_sym(&mut self, t: Token) -> Sym {
        let (lo, hi) = if t.raw { (t.lo + 2, t.hi) } else { (t.lo, t.hi) };
        let s = self.lx.text(lo, hi);
        self.sy.intern(s)
    }

    pub(super) fn expect_ident(&mut self) -> PResult<Sym> {
        if self.is(T::Ident) {
            let t = self.bump();
            Ok(self.ident_sym(t))
        } else if self.is(T::Reserved) {
            let t = self.bump();
            self.error(sp_of(t), "expected identifier, found reserved keyword");
            Err(Fail)
        } else {
            Err(self.expected("identifier"))
        }
    }

    #[inline]
    pub(super) fn lo(&self) -> u32 {
        self.buf[self.head].lo
    }

    #[inline]
    pub(super) fn sp_from(&self, lo: u32) -> Sp {
        Sp { lo, hi: if self.prev_hi < lo { lo } else { self.prev_hi } }
    }

    // ------------------------------------------------------------ errors

    pub(super) fn error(&mut self, sp: Sp, msg: &str) {
        if self.suppress {
            return;
        }
        self.suppress = true;
        self.diags.push(Diag {
            level: Level::Error,
            code: None,
            msg: String::from(msg),
            span: Span { file: self.file, lo: sp.lo, hi: sp.hi },
        });
    }

    /// Reports "expected X, found Y" at the current token.
    pub(super) fn expected(&mut self, what: &str) -> Fail {
        let t = self.cur();
        let mut m = String::from("expected ");
        m.push_str(what);
        m.push_str(", found ");
        match t.kind {
            k if k == T::Ident || (k as u8) >= (T::As as u8) => {
                m.push('`');
                m.push_str(core::str::from_utf8(self.text(t)).unwrap_or("?"));
                m.push('`');
            }
            k => m.push_str(describe(k)),
        }
        self.error(sp_of(t), &m);
        Fail
    }

    pub(super) fn enter(&mut self) -> PResult<()> {
        if self.depth >= MAX_DEPTH {
            let sp = sp_of(self.cur());
            self.error(sp, if cfg!(feature = "board") { "nesting too deep: rsc allows 64 levels" } else { "nesting too deep: rsc allows 256 levels" });
            return Err(Fail);
        }
        self.depth += 1;
        #[cfg(test)]
        {
            let here = 0u8;
            super::tests::stack_probe(&here as *const u8 as usize, self.depth);
        }
        Ok(())
    }

    #[inline]
    pub(super) fn leave(&mut self) {
        self.depth -= 1;
    }

    // ------------------------------------------------------------ lists

    pub(super) fn mark<E>(&self) -> usize
    where
        Ast: Store<E>,
    {
        <Ast as Store<E>>::vec(&self.sc).len()
    }

    pub(super) fn spush<E>(&mut self, x: E)
    where
        Ast: Store<E>,
    {
        <Ast as Store<E>>::vec_mut(&mut self.sc).push(x)
    }

    /// Moves the scratch elements above `m` into the arena as a list.
    pub(super) fn finish<E: Copy>(&mut self, m: usize) -> List<E>
    where
        Ast: Store<E>,
    {
        let dst = <Ast as Store<E>>::vec_mut(&mut self.ast);
        let start = dst.len();
        let src = <Ast as Store<E>>::vec(&self.sc);
        let len = src.len() - m;
        if len == 0 {
            return List::EMPTY;
        }
        dst.extend_from_slice(&src[m..]);
        <Ast as Store<E>>::vec_mut(&mut self.sc).truncate(m);
        List::new(start, len)
    }

    /// Saves the length of every scratch vector, for [`Parser::restore`].
    pub(super) fn save(&mut self) -> usize {
        let at = self.marks.len();
        self.sc.lens(&mut self.marks);
        at
    }

    /// After a failure: drops what the failed construct left in scratch.
    pub(super) fn restore(&mut self, at: usize) {
        self.sc.truncate(&self.marks[at..]);
        self.marks.truncate(at);
    }

    pub(super) fn unsave(&mut self, at: usize) {
        self.marks.truncate(at);
    }

    // ------------------------------------------------------------ recovery

    /// Skips to the end of a broken statement that started at brace
    /// level `level`: past a `;` at that level, or up to the `}` that
    /// closes it.
    pub(super) fn recover_stmt(&mut self, level: u32, start: u32) {
        let mut depth = 0u32; // ( and [ opened while skipping
        loop {
            let k = self.kind();
            if k == T::Eof || self.braces < level {
                break;
            }
            if self.braces == level {
                if k == T::CloseBrace {
                    break;
                }
                if k == T::Semi && depth == 0 {
                    self.bump();
                    break;
                }
            }
            match k {
                T::OpenParen | T::OpenBracket => depth += 1,
                T::CloseParen | T::CloseBracket => depth = depth.saturating_sub(1),
                _ => {}
            }
            self.bump();
        }
        self.progress(start);
        self.suppress = false;
    }

    /// After recovery: if nothing at all was consumed since `start` (a
    /// token count), consumes one token, unless it is a `}` or the end.
    fn progress(&mut self, start: u32) {
        if self.ntok == start && !self.is(T::CloseBrace) {
            self.bump();
        }
    }

    /// Skips to the start of the next item at brace level `level`, or up
    /// to the `}` that closes that level. At the top of a file (`top`) a
    /// stray `}` is skipped too.
    pub(super) fn recover_item(&mut self, level: u32, top: bool, start: u32) {
        let mut first = true;
        loop {
            let k = self.kind();
            if k == T::Eof || self.braces < level {
                break;
            }
            if self.braces == level {
                if k == T::CloseBrace && !top {
                    break;
                }
                if !first && self.at_item_keyword() {
                    break;
                }
            }
            first = false;
            self.bump();
        }
        if top && self.ntok == start {
            self.bump();
        } else {
            self.progress(start);
        }
        self.suppress = false;
    }

    /// Ends error suppression: the parser is at a statement or item
    /// boundary again.
    pub(super) fn resync(&mut self) {
        self.suppress = false;
    }

    fn at_item_keyword(&self) -> bool {
        matches!(
            self.kind(),
            T::Fn
                | T::Struct
                | T::Enum
                | T::Impl
                | T::Trait
                | T::Mod
                | T::Use
                | T::Static
                | T::Const
                | T::Type
                | T::Extern
                | T::Pub
                | T::Unsafe
                | T::Pound
                | T::DocOuter
        )
    }

    // ------------------------------------------------------------ bodies

    /// At `{`: steps over the block without parsing it. Returns its span.
    pub(super) fn skip_block(&mut self) -> Sp {
        let lo = self.lo();
        if self.rec > 0 {
            // inside a macro call whose tokens are kept: go token by token
            self.skip_balanced();
            return self.sp_from(lo);
        }
        let mut stack: Vec<T> = Vec::new();
        let mut hi = lo;
        let mut done = false;
        while self.n > 0 {
            let t = self.buf[self.head];
            if t.kind == T::Eof {
                done = true;
                hi = t.hi;
                break;
            }
            self.head = (self.head + 1) % RING;
            self.n -= 1;
            hi = t.hi;
            if delim_step(&mut stack, t.kind) {
                done = true;
                break;
            }
        }
        if !done {
            hi = self.lx.skip_group(&mut stack);
        }
        self.fill(0);
        self.prev_hi = hi;
        if hi > lo && self.lx_src_byte(hi - 1) != b'}' {
            self.error(Sp { lo, hi: lo + 1 }, "this block is not closed");
        }
        Sp { lo, hi }
    }

    fn lx_src_byte(&self, pos: u32) -> u8 {
        let b = self.lx.base();
        let s = self.lx.src();
        if pos >= b && ((pos - b) as usize) < s.len() {
            s[(pos - b) as usize]
        } else {
            0
        }
    }

    /// At an opening delimiter: consumes through its match.
    pub(super) fn skip_balanced(&mut self) {
        let mut depth = 0u32;
        loop {
            match self.kind() {
                T::Eof => return,
                T::OpenParen | T::OpenBrace | T::OpenBracket => depth += 1,
                T::CloseParen | T::CloseBrace | T::CloseBracket => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        self.bump();
                        return;
                    }
                }
                _ => {}
            }
            self.bump();
        }
    }

    /// Steps over an expression up to (not including) the `;` at this
    /// level: a lazily parsed const or static initializer.
    pub(super) fn skip_to_semi(&mut self) -> Sp {
        let lo = self.lo();
        let mut depth = 0u32;
        loop {
            match self.kind() {
                T::Eof => break,
                T::Semi if depth == 0 => break,
                T::OpenParen | T::OpenBrace | T::OpenBracket => depth += 1,
                T::CloseParen | T::CloseBrace | T::CloseBracket => {
                    if depth == 0 {
                        break;
                    }
                    depth -= 1;
                }
                _ => {}
            }
            self.bump();
        }
        self.sp_from(lo)
    }

    // ------------------------------------------------------------ token trees

    /// At an opening delimiter: copies the tokens inside it into
    /// `ast.tokens` and consumes through the matching closer.
    pub(super) fn token_tree(&mut self) -> PResult<(Delim, List<Token>)> {
        let open = self.kind();
        let delim = match open {
            T::OpenParen => Delim::Paren,
            T::OpenBracket => Delim::Bracket,
            T::OpenBrace => Delim::Brace,
            _ => return Err(self.expected("one of `(`, `[` or `{`")),
        };
        let open_tok = self.bump();
        let start = self.ast.tokens.len();
        self.rec += 1;
        let base = self.delims.len();
        self.delims.push(closer(open));
        let mut ok = true;
        loop {
            let k = self.kind();
            match k {
                T::Eof => {
                    self.rec -= 1;
                    self.delims.truncate(base);
                    self.error(sp_of(open_tok), "this delimiter is not closed");
                    return Err(Fail);
                }
                T::OpenParen | T::OpenBrace | T::OpenBracket => self.delims.push(closer(k)),
                T::CloseParen | T::CloseBrace | T::CloseBracket => {
                    let want = self.delims.pop().unwrap_or(T::Eof);
                    if want != k {
                        ok = false;
                    }
                    if self.delims.len() == base {
                        break;
                    }
                }
                _ => {}
            }
            self.bump();
        }
        self.rec -= 1;
        let end = self.ast.tokens.len();
        let t = self.bump();
        if !ok {
            self.error(sp_of(t), "mismatched closing delimiter");
            return Err(Fail);
        }
        Ok((delim, List::new(start, end - start)))
    }

    // ------------------------------------------------------------ attributes

    /// Outer attributes and doc comments.
    pub(super) fn outer_attrs(&mut self) -> PResult<List<Attr>> {
        if !self.is(T::Pound) && !self.is(T::DocOuter) {
            return Ok(List::EMPTY);
        }
        let m = self.mark::<Attr>();
        loop {
            if self.is(T::DocOuter) {
                let sp = self.doc_run(T::DocOuter);
                self.spush(Attr { inner: false, kind: AttrKind::Doc, sp });
            } else if self.is(T::Pound) && self.peek_kind(1) == T::OpenBracket {
                let a = self.attr(false)?;
                self.spush(a);
            } else {
                break;
            }
        }
        Ok(self.finish(m))
    }

    /// Inner attributes (`#![...]`, `//!`) at the start of a file, module
    /// or block, pushed to scratch for the caller's list.
    pub(super) fn inner_attrs_into_scratch(&mut self) -> PResult<()> {
        loop {
            if self.is(T::DocInner) {
                let sp = self.doc_run(T::DocInner);
                self.spush(Attr { inner: true, kind: AttrKind::Doc, sp });
            } else if self.is(T::Pound) && self.peek_kind(1) == T::Not && self.peek_kind(2) == T::OpenBracket {
                let a = self.attr(true)?;
                self.spush(a);
            } else {
                return Ok(());
            }
        }
    }

    pub(super) fn inner_attrs(&mut self) -> PResult<List<Attr>> {
        let m = self.mark::<Attr>();
        self.inner_attrs_into_scratch()?;
        Ok(self.finish(m))
    }

    /// A doc comment, and the line doc comments of the same kind right
    /// after it, as one span.
    fn doc_run(&mut self, k: T) -> Sp {
        let t = self.bump();
        let mut sp = sp_of(t);
        if self.text(t).starts_with(b"/*") {
            return sp;
        }
        while self.is(k) && !self.text(self.cur()).starts_with(b"/*") {
            let n = self.bump();
            sp.hi = n.hi;
        }
        sp
    }

    /// `#[path args]` or `#![path args]`
    fn attr(&mut self, inner: bool) -> PResult<Attr> {
        let lo = self.lo();
        self.bump(); // #
        if inner {
            self.bump(); // !
        }
        self.expect(T::OpenBracket)?;
        if self.is(T::Unsafe) && self.peek_kind(1) == T::OpenParen {
            // `#[unsafe(no_mangle)]` (2024): keep the inner attribute
            self.bump();
            self.bump();
            let a = self.attr_inner()?;
            self.expect(T::CloseParen)?;
            self.expect(T::CloseBracket)?;
            return Ok(Attr { inner, kind: a, sp: self.sp_from(lo) });
        }
        let kind = self.attr_inner()?;
        self.expect(T::CloseBracket)?;
        Ok(Attr { inner, kind, sp: self.sp_from(lo) })
    }

    fn attr_inner(&mut self) -> PResult<AttrKind> {
        let path = self.path_mod()?;
        let (args, meta) = match self.kind() {
            T::OpenParen | T::OpenBracket | T::OpenBrace => {
                let (d, toks) = self.token_tree()?;
                let meta = if d == Delim::Paren { self.meta_from_tokens(path, toks) } else { None };
                (AttrArgs::Delim(d, toks), meta)
            }
            T::Eq => {
                self.bump();
                let e = self.expr()?;
                let meta = match self.ast[e].kind {
                    ExprKind::Lit(_) => Some(self.ast.push(Meta::NameValue(path, e))),
                    _ => None,
                };
                (AttrArgs::Eq(e), meta)
            }
            _ => (AttrArgs::Empty, Some(self.ast.push(Meta::Word(path)))),
        };
        Ok(AttrKind::Normal { path, args, meta })
    }

    /// Parses `path(tokens)` as a meta list, if the tokens have that form.
    pub(super) fn meta_from_tokens(&mut self, path: PathId, toks: List<Token>) -> Option<MetaId> {
        let save = self.save();
        let mut i = toks.start as usize;
        let end = (toks.start + toks.len) as usize;
        let m = self.mark::<MetaId>();
        let mut ok = true;
        while i < end {
            match self.meta_item(&mut i, end) {
                Some(x) => self.spush(x),
                None => {
                    ok = false;
                    break;
                }
            }
            if i < end {
                if self.ast.tokens[i].kind != T::Comma {
                    ok = false;
                    break;
                }
                i += 1;
            }
        }
        if !ok {
            self.restore(save);
            return None;
        }
        self.unsave(save);
        let l = self.finish(m);
        Some(self.ast.push(Meta::List(path, l)))
    }

    fn meta_item(&mut self, i: &mut usize, end: usize) -> Option<MetaId> {
        let t = self.ast.tokens[*i];
        if let Some(e) = self.lit_from_token(t) {
            *i += 1;
            return Some(self.ast.push(Meta::Lit(e)));
        }
        // a path of identifiers
        let m = self.mark::<PathSeg>();
        let mut global = false;
        if t.kind == T::PathSep {
            global = true;
            *i += 1;
        }
        loop {
            if *i >= end {
                return None;
            }
            let t = self.ast.tokens[*i];
            let name = match t.kind {
                T::Ident => self.ident_sym(t),
                T::SelfLower => sym::SELF_LOWER,
                T::SelfUpper => sym::SELF_UPPER,
                T::Super => sym::SUPER,
                T::Crate => sym::CRATE,
                // keywords as meta names: `#[cfg(feature = "x", unsafe)]`
                k if (k as u8) >= (T::As as u8) => {
                    let s = self.lx.text(t.lo, t.hi);
                    self.sy.intern(s)
                }
                _ => return None,
            };
            self.spush(PathSeg { name, args: None, sp: sp_of(t) });
            *i += 1;
            if *i < end && self.ast.tokens[*i].kind == T::PathSep {
                *i += 1;
                continue;
            }
            break;
        }
        let segs = self.finish(m);
        let path = self.ast.push(Path { segs, qself: None, qpos: 0, global });
        if *i < end && self.ast.tokens[*i].kind == T::Eq {
            *i += 1;
            if *i >= end {
                return None;
            }
            let t = self.ast.tokens[*i];
            let e = self.lit_from_token(t)?;
            *i += 1;
            return Some(self.ast.push(Meta::NameValue(path, e)));
        }
        if *i < end && self.ast.tokens[*i].kind == T::OpenParen {
            // find the matching `)`
            let open = *i;
            let mut depth = 0u32;
            let mut j = open;
            while j < end {
                match self.ast.tokens[j].kind {
                    T::OpenParen | T::OpenBracket | T::OpenBrace => depth += 1,
                    T::CloseParen | T::CloseBracket | T::CloseBrace => {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    _ => {}
                }
                j += 1;
            }
            if j >= end {
                return None;
            }
            let mut k = open + 1;
            let m = self.mark::<MetaId>();
            while k < j {
                let x = self.meta_item(&mut k, j)?;
                self.spush(x);
                if k < j {
                    if self.ast.tokens[k].kind != T::Comma {
                        return None;
                    }
                    k += 1;
                }
            }
            *i = j + 1;
            let l = self.finish(m);
            return Some(self.ast.push(Meta::List(path, l)));
        }
        Some(self.ast.push(Meta::Word(path)))
    }

    /// A literal expression for a literal token (or `true`/`false`).
    pub(super) fn lit_from_token(&mut self, t: Token) -> Option<ExprId> {
        let kind = match t.kind {
            T::Int => LitKind::Int,
            T::Float => LitKind::Float,
            T::Char => LitKind::Char,
            T::Byte => LitKind::Byte,
            T::Str | T::RawStr => LitKind::Str,
            T::ByteStr | T::RawByteStr => LitKind::ByteStr,
            T::CStr | T::RawCStr => LitKind::CStr,
            T::True => LitKind::Bool(true),
            T::False => LitKind::Bool(false),
            _ => return None,
        };
        let suffix = if t.suffix_len > 0 {
            let s = self.lx.text(t.hi - t.suffix_len as u32, t.hi);
            suffix_of(s)
        } else {
            Suffix::None
        };
        Some(self.ast.push(Expr { kind: ExprKind::Lit(Lit { kind, suffix }), sp: sp_of(t) }))
    }

    // ------------------------------------------------------------ macros

    /// After `path`, at `!`: a macro call. Built-in macros get their
    /// arguments parsed too.
    pub(super) fn mac_call(&mut self, path: PathId, lo: u32) -> PResult<MacroId> {
        self.expect(T::Not)?;
        let builtin = self.builtin_name(path);
        let delim = match self.kind() {
            T::OpenParen => Delim::Paren,
            T::OpenBracket => Delim::Bracket,
            T::OpenBrace => Delim::Brace,
            _ => return Err(self.expected("one of `(`, `[` or `{`")),
        };
        let (tokens, args) = match builtin {
            Some(name) => {
                let close = closer(self.kind());
                self.bump();
                let start = self.ast.tokens.len();
                self.rec += 1;
                let r = self.builtin_args(name, close);
                self.rec -= 1;
                let args = r?;
                let end = self.ast.tokens.len();
                self.expect(close)?;
                (List::new(start, end - start), args)
            }
            None => {
                let (_, toks) = self.token_tree()?;
                (toks, MacArgs::Tokens)
            }
        };
        let sp = self.sp_from(lo);
        Ok(self.ast.push(MacCall { path, delim, tokens, args, sp }))
    }

    fn builtin_name(&self, path: PathId) -> Option<Sym> {
        let p = self.ast[path];
        if p.segs.len != 1 || p.qself.is_some() || p.global {
            return None;
        }
        let s = self.ast.list(p.segs)[0];
        if s.args.is_some() {
            return None;
        }
        if s.name.index() >= sym::PRINTLN.index() && s.name.index() <= sym::MATCHES.index() {
            Some(s.name)
        } else {
            None
        }
    }

    fn builtin_args(&mut self, name: Sym, close: T) -> PResult<MacArgs> {
        if name == sym::VEC {
            if self.is(close) {
                return Ok(MacArgs::Exprs(List::EMPTY));
            }
            let first = self.expr()?;
            if self.eat(T::Semi) {
                let n = self.expr()?;
                return Ok(MacArgs::Repeat(first, n));
            }
            let m = self.mark::<ExprId>();
            self.spush(first);
            while self.eat(T::Comma) {
                if self.is(close) {
                    break;
                }
                let e = self.expr()?;
                self.spush(e);
            }
            return Ok(MacArgs::Exprs(self.finish(m)));
        }
        if name == sym::MATCHES {
            let e = self.expr()?;
            self.expect(T::Comma)?;
            let p = self.pat_top()?;
            let guard = if self.eat(T::If) { Some(self.expr()?) } else { None };
            self.eat(T::Comma);
            return Ok(MacArgs::Matches(e, p, guard));
        }
        let pre_n = if name == sym::WRITE || name == sym::WRITELN || name == sym::ASSERT || name == sym::DEBUG_ASSERT {
            1
        } else if name.index() >= sym::ASSERT_EQ.index() && name.index() <= sym::DEBUG_ASSERT_NE.index() {
            2
        } else {
            0
        };
        let m = self.mark::<ExprId>();
        for i in 0..pre_n {
            if i > 0 {
                self.expect(T::Comma)?;
            }
            let e = self.expr()?;
            self.spush(e);
        }
        let pre = self.finish(m);
        if pre_n > 0 && !self.is(close) {
            self.expect(T::Comma)?;
        }
        if self.is(close) {
            return Ok(MacArgs::Format { pre, fmt: None, args: List::EMPTY });
        }
        let t = self.cur();
        let fmt = match t.kind {
            T::Str | T::RawStr => {
                self.bump();
                self.lit_from_token(t)
            }
            _ => {
                let sp = sp_of(t);
                self.error(sp, "format argument must be a string literal");
                return Err(Fail);
            }
        };
        let m = self.mark::<FmtArg>();
        while self.eat(T::Comma) {
            if self.is(close) {
                break;
            }
            let mut name = None;
            if self.is(T::Ident) && self.peek_kind(1) == T::Eq {
                let t = self.bump();
                name = Some(self.ident_sym(t));
                self.bump();
            }
            let expr = self.expr()?;
            self.spush(FmtArg { name, expr });
        }
        let args = self.finish(m);
        Ok(MacArgs::Format { pre, fmt, args })
    }
}

pub fn sp_of(t: Token) -> Sp {
    Sp { lo: t.lo, hi: t.hi }
}

pub fn closer(open: T) -> T {
    match open {
        T::OpenParen => T::CloseParen,
        T::OpenBracket => T::CloseBracket,
        _ => T::CloseBrace,
    }
}

pub fn suffix_of(s: &[u8]) -> Suffix {
    match s {
        b"u8" => Suffix::U8,
        b"u16" => Suffix::U16,
        b"u32" => Suffix::U32,
        b"u64" => Suffix::U64,
        b"u128" => Suffix::U128,
        b"usize" => Suffix::Usize,
        b"i8" => Suffix::I8,
        b"i16" => Suffix::I16,
        b"i32" => Suffix::I32,
        b"i64" => Suffix::I64,
        b"i128" => Suffix::I128,
        b"isize" => Suffix::Isize,
        b"f32" => Suffix::F32,
        b"f64" => Suffix::F64,
        _ => Suffix::None,
    }
}
