//! The lexer. It runs on demand: the parser pulls one token at a time, so
//! no token vector for a whole file ever exists. It owns its source bytes
//! (a whole file, or one body's span copied out) and adds `base` to every
//! position, so spans are always offsets in the original file.
//!
//! The lexer checks every literal (escapes, digits, suffixes), so the
//! value decoders in `lit.rs` can't fail.

use alloc::string::String;
use alloc::vec::Vec;

use super::token::{keyword, Edition, Token, T};
use crate::diag::{Diag, FileId, Level, Span};

pub struct Lexer {
    src: Vec<u8>,
    pos: usize,
    base: u32,
    file: FileId,
    ed: Edition,
    pub diags: Vec<Diag>,
}

#[inline]
pub fn is_ident_start(c: u8) -> bool {
    c.is_ascii_alphabetic() || c == b'_' || c >= 0x80
}

#[inline]
pub fn is_ident_continue(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_' || c >= 0x80
}

/// The length of the non-ASCII whitespace character (U+0085, U+200E,
/// U+200F, U+2028, U+2029) at the start of `s`, or 0.
fn unicode_space(s: &[u8]) -> usize {
    match s {
        [0xc2, 0x85, ..] => 2,
        [0xe2, 0x80, 0x8e | 0x8f | 0xa8 | 0xa9, ..] => 3,
        _ => 0,
    }
}

fn utf8_len(c: u8) -> usize {
    if c < 0x80 {
        1
    } else if c >= 0xf0 {
        4
    } else if c >= 0xe0 {
        3
    } else {
        2
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum StrKind {
    Str,
    Byte,
    C,
}

impl Lexer {
    /// `src` holds the bytes; `base` is the file offset of `src[0]`.
    pub fn new(src: Vec<u8>, base: u32, file: FileId, ed: Edition) -> Lexer {
        let mut lx = Lexer { src, pos: 0, base, file, ed, diags: Vec::new() };
        if core::str::from_utf8(&lx.src).is_err() {
            lx.err_at(0, 0, "source is not valid UTF-8");
        }
        // a shebang line, but not `#![attr]`
        if lx.src.starts_with(b"#!") && base == 0 {
            let mut i = 2;
            while i < lx.src.len() && (lx.src[i] == b' ' || lx.src[i] == b'\t') {
                i += 1;
            }
            if i >= lx.src.len() || lx.src[i] != b'[' {
                while lx.pos < lx.src.len() && lx.src[lx.pos] != b'\n' {
                    lx.pos += 1;
                }
            }
        }
        lx
    }

    pub fn into_src(self) -> Vec<u8> {
        self.src
    }

    pub fn src(&self) -> &[u8] {
        &self.src
    }

    pub fn base(&self) -> u32 {
        self.base
    }

    /// The text of a token (positions are file offsets).
    pub fn text(&self, lo: u32, hi: u32) -> &[u8] {
        &self.src[(lo - self.base) as usize..(hi - self.base) as usize]
    }

    fn err_at(&mut self, lo: usize, hi: usize, msg: &str) {
        self.diags.push(Diag {
            level: Level::Error,
            code: None,
            msg: String::from(msg),
            span: Span { file: self.file, lo: self.base + lo as u32, hi: self.base + hi as u32 },
        });
    }

    #[inline]
    fn at(&self, i: usize) -> u8 {
        if i < self.src.len() {
            self.src[i]
        } else {
            0
        }
    }

    fn tok(&self, kind: T, lo: usize) -> Token {
        Token { lo: self.base + lo as u32, hi: self.base + self.pos as u32, kind, suffix_len: 0, raw: false }
    }

    /// Skips whitespace and plain comments. Returns a doc comment token if it
    /// meets one.
    fn trivia(&mut self) -> Option<Token> {
        loop {
            let c = self.at(self.pos);
            match c {
                b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c => self.pos += 1,
                b'/' if self.at(self.pos + 1) == b'/' => {
                    let lo = self.pos;
                    let c2 = self.at(self.pos + 2);
                    let kind = if c2 == b'/' && self.at(self.pos + 3) != b'/' {
                        Some(T::DocOuter)
                    } else if c2 == b'!' {
                        Some(T::DocInner)
                    } else {
                        None
                    };
                    while self.pos < self.src.len() && self.src[self.pos] != b'\n' {
                        self.pos += 1;
                    }
                    if let Some(k) = kind {
                        let mut hi = self.pos;
                        if hi > lo && self.src[hi - 1] == b'\r' {
                            hi -= 1;
                        }
                        return Some(Token {
                            lo: self.base + lo as u32,
                            hi: self.base + hi as u32,
                            kind: k,
                            suffix_len: 0,
                            raw: false,
                        });
                    }
                }
                b'/' if self.at(self.pos + 1) == b'*' => {
                    let lo = self.pos;
                    let c2 = self.at(self.pos + 2);
                    let kind = if c2 == b'*' && self.at(self.pos + 3) != b'*' && self.at(self.pos + 3) != b'/' {
                        Some(T::DocOuter)
                    } else if c2 == b'!' {
                        Some(T::DocInner)
                    } else {
                        None
                    };
                    self.pos += 2;
                    let mut depth = 1u32;
                    while depth > 0 {
                        if self.pos >= self.src.len() {
                            self.err_at(lo, lo + 2, "unterminated block comment");
                            break;
                        }
                        let a = self.src[self.pos];
                        let b = self.at(self.pos + 1);
                        if a == b'/' && b == b'*' {
                            depth += 1;
                            self.pos += 2;
                        } else if a == b'*' && b == b'/' {
                            depth -= 1;
                            self.pos += 2;
                        } else {
                            self.pos += 1;
                        }
                    }
                    if let Some(k) = kind {
                        return Some(self.tok(k, lo));
                    }
                }
                0xc2 | 0xe2 => {
                    let n = unicode_space(&self.src[self.pos..]);
                    if n == 0 {
                        return None;
                    }
                    self.pos += n;
                }
                _ => return None,
            }
        }
    }

    pub fn next(&mut self) -> Token {
        loop {
            if let Some(t) = self.token() {
                return t;
            }
        }
    }

    /// One token, or None after skipping a character that starts none.
    fn token(&mut self) -> Option<Token> {
        if let Some(t) = self.trivia() {
            return Some(t);
        }
        let lo = self.pos;
        if lo >= self.src.len() {
            return Some(Token::eof(self.base + self.src.len() as u32));
        }
        let c = self.src[lo];
        let c1 = self.at(lo + 1);
        // literal prefixes and raw identifiers
        match c {
            b'b' if c1 == b'\'' => {
                self.pos += 1;
                return Some(self.char_lit(lo, T::Byte));
            }
            b'b' if c1 == b'"' => {
                self.pos += 1;
                return Some(self.string(lo, T::ByteStr, StrKind::Byte));
            }
            b'c' if c1 == b'"' => {
                self.pos += 1;
                return Some(self.string(lo, T::CStr, StrKind::C));
            }
            b'b' | b'c' if c1 == b'r' && (self.at(lo + 2) == b'"' || self.at(lo + 2) == b'#') => {
                if let Some(t) = self.raw_string(lo, lo + 2, if c == b'b' { T::RawByteStr } else { T::RawCStr }) {
                    return Some(t);
                }
            }
            b'r' if c1 == b'"' || c1 == b'#' => {
                if let Some(t) = self.raw_string(lo, lo + 1, T::RawStr) {
                    return Some(t);
                }
                if c1 == b'#' && is_ident_start(self.at(lo + 2)) {
                    self.pos = lo + 2;
                    while is_ident_continue(self.at(self.pos)) {
                        self.pos += 1;
                    }
                    let mut t = self.tok(T::Ident, lo);
                    t.raw = true;
                    return Some(t);
                }
            }
            _ => {}
        }
        if is_ident_start(c) {
            self.pos += 1;
            self.ident_rest();
            let text = &self.src[lo..self.pos];
            let k = if text == b"_" { T::Underscore } else { keyword(text, self.ed) };
            return Some(self.tok(k, lo));
        }
        if c.is_ascii_digit() {
            return Some(self.number(lo));
        }
        self.pos += 1;
        let k = match c {
            b';' => T::Semi,
            b',' => T::Comma,
            b'(' => T::OpenParen,
            b')' => T::CloseParen,
            b'{' => T::OpenBrace,
            b'}' => T::CloseBrace,
            b'[' => T::OpenBracket,
            b']' => T::CloseBracket,
            b'@' => T::At,
            b'#' => T::Pound,
            b'~' => T::Tilde,
            b'?' => T::Question,
            b'$' => T::Dollar,
            b'\'' => return Some(self.quote(lo)),
            b'"' => {
                self.pos = lo;
                return Some(self.string(lo, T::Str, StrKind::Str));
            }
            b':' => self.pick(b':', T::PathSep, T::Colon),
            b'.' => {
                if self.at(self.pos) == b'.' {
                    self.pos += 1;
                    match self.at(self.pos) {
                        b'.' => {
                            self.pos += 1;
                            T::DotDotDot
                        }
                        b'=' => {
                            self.pos += 1;
                            T::DotDotEq
                        }
                        _ => T::DotDot,
                    }
                } else {
                    T::Dot
                }
            }
            b'=' => match self.at(self.pos) {
                b'=' => {
                    self.pos += 1;
                    T::EqEq
                }
                b'>' => {
                    self.pos += 1;
                    T::FatArrow
                }
                _ => T::Eq,
            },
            b'!' => self.pick(b'=', T::Ne, T::Not),
            b'<' => match self.at(self.pos) {
                b'=' => {
                    self.pos += 1;
                    T::Le
                }
                b'<' => {
                    self.pos += 1;
                    self.pick(b'=', T::ShlEq, T::Shl)
                }
                _ => T::Lt,
            },
            b'>' => match self.at(self.pos) {
                b'=' => {
                    self.pos += 1;
                    T::Ge
                }
                b'>' => {
                    self.pos += 1;
                    self.pick(b'=', T::ShrEq, T::Shr)
                }
                _ => T::Gt,
            },
            b'-' => match self.at(self.pos) {
                b'=' => {
                    self.pos += 1;
                    T::MinusEq
                }
                b'>' => {
                    self.pos += 1;
                    T::RArrow
                }
                _ => T::Minus,
            },
            b'&' => match self.at(self.pos) {
                b'&' => {
                    self.pos += 1;
                    T::AndAnd
                }
                b'=' => {
                    self.pos += 1;
                    T::AndEq
                }
                _ => T::And,
            },
            b'|' => match self.at(self.pos) {
                b'|' => {
                    self.pos += 1;
                    T::OrOr
                }
                b'=' => {
                    self.pos += 1;
                    T::OrEq
                }
                _ => T::Or,
            },
            b'+' => self.pick(b'=', T::PlusEq, T::Plus),
            b'*' => self.pick(b'=', T::StarEq, T::Star),
            b'/' => self.pick(b'=', T::SlashEq, T::Slash),
            b'^' => self.pick(b'=', T::CaretEq, T::Caret),
            b'%' => self.pick(b'=', T::PercentEq, T::Percent),
            _ => {
                let n = utf8_len(c);
                self.pos = (lo + n).min(self.src.len());
                self.err_at(lo, self.pos, "unknown start of token");
                return None;
            }
        };
        Some(self.tok(k, lo))
    }

    /// Scans the rest of an identifier (stopping at non-ASCII whitespace).
    fn ident_rest(&mut self) {
        loop {
            let c = self.at(self.pos);
            if c >= 0x80 && unicode_space(&self.src[self.pos..]) > 0 {
                return;
            }
            if !is_ident_continue(c) {
                return;
            }
            self.pos += 1;
        }
    }

    #[inline]
    fn pick(&mut self, c: u8, yes: T, no: T) -> T {
        if self.at(self.pos) == c {
            self.pos += 1;
            yes
        } else {
            no
        }
    }

    /// After `'`: a char literal or a lifetime.
    fn quote(&mut self, lo: usize) -> Token {
        let c = self.at(self.pos);
        if c != b'\\' && is_ident_start(c) {
            let n = utf8_len(c);
            if self.at(self.pos + n) != b'\'' {
                // a lifetime or label
                self.pos += n;
                while is_ident_continue(self.at(self.pos)) {
                    self.pos += 1;
                }
                if self.at(self.pos) == b'\'' {
                    self.pos += 1;
                    self.err_at(lo, self.pos, "character literal may only contain one codepoint");
                    return self.tok(T::Char, lo);
                }
                return self.tok(T::Lifetime, lo);
            }
        }
        self.pos = lo;
        self.char_lit(lo, T::Char)
    }

    /// At `'` (with any prefix already consumed): a char or byte literal.
    fn char_lit(&mut self, lo: usize, kind: T) -> Token {
        self.pos += 1; // the quote
        let byte = kind == T::Byte;
        let mut count = 0;
        loop {
            let c = self.at(self.pos);
            if self.pos >= self.src.len() || c == b'\n' {
                self.err_at(lo, self.pos, "unterminated character literal");
                return self.tok(kind, lo);
            }
            if c == b'\'' {
                break;
            }
            if c == b'\\' {
                self.escape(if byte { StrKind::Byte } else { StrKind::Str }, false);
            } else {
                if byte && c >= 0x80 {
                    self.err_at(self.pos, self.pos + 1, "non-ASCII character in byte literal");
                }
                if c == b'\t' || c == b'\r' {
                    self.err_at(self.pos, self.pos + 1, "character literal must escape this character");
                }
                self.pos += utf8_len(c);
            }
            count += 1;
        }
        self.pos += 1;
        if count == 0 {
            self.err_at(lo, self.pos, "empty character literal");
        } else if count > 1 {
            self.err_at(lo, self.pos, "character literal may only contain one codepoint");
        }
        self.finish_lit(kind, lo)
    }

    /// One escape sequence starting at `\`. `in_str` allows the line
    /// continuation `\` + newline.
    fn escape(&mut self, kind: StrKind, in_str: bool) {
        let lo = self.pos;
        self.pos += 1;
        let c = self.at(self.pos);
        self.pos += 1;
        match c {
            b'n' | b'r' | b't' | b'\\' | b'0' | b'\'' | b'"' => {}
            b'\n' if in_str => {}
            b'\r' if in_str && self.at(self.pos) == b'\n' => self.pos += 1,
            b'x' => {
                let h = self.at(self.pos);
                let l = self.at(self.pos + 1);
                if !h.is_ascii_hexdigit() || !l.is_ascii_hexdigit() {
                    self.err_at(lo, self.pos, "invalid `\\x` escape: needs two hex digits");
                    return;
                }
                self.pos += 2;
                if kind == StrKind::Str && h > b'7' {
                    self.err_at(lo, self.pos, "out of range hex escape: must be at most `\\x7f`");
                }
                if kind == StrKind::C && h == b'0' && l == b'0' {
                    self.err_at(lo, self.pos, "null character in C string literal");
                }
            }
            b'u' => {
                if kind == StrKind::Byte {
                    self.err_at(lo, self.pos, "unicode escape in byte string");
                }
                if self.at(self.pos) != b'{' {
                    self.err_at(lo, self.pos, "incorrect unicode escape sequence");
                    return;
                }
                self.pos += 1;
                let mut v: u32 = 0;
                let mut digits = 0;
                loop {
                    let d = self.at(self.pos);
                    if d == b'}' {
                        self.pos += 1;
                        break;
                    }
                    if d == b'_' && digits > 0 {
                        self.pos += 1;
                        continue;
                    }
                    if !d.is_ascii_hexdigit() {
                        self.err_at(lo, self.pos, "invalid character in unicode escape");
                        return;
                    }
                    v = v.wrapping_mul(16) + (d as char).to_digit(16).unwrap_or(0);
                    digits += 1;
                    self.pos += 1;
                }
                if digits == 0 || digits > 6 || v > 0x10ffff || (0xd800..0xe000).contains(&v) {
                    self.err_at(lo, self.pos, "invalid unicode character escape");
                }
                if kind == StrKind::C && v == 0 {
                    self.err_at(lo, self.pos, "null character in C string literal");
                }
            }
            _ => {
                if c >= 0x80 {
                    self.pos += utf8_len(c) - 1;
                }
                self.err_at(lo, self.pos, "unknown character escape");
            }
        }
    }

    /// At `"` (with any prefix consumed).
    fn string(&mut self, lo: usize, kind: T, sk: StrKind) -> Token {
        self.pos += 1;
        loop {
            if self.pos >= self.src.len() {
                self.err_at(lo, self.pos, "unterminated double quote string");
                return self.tok(kind, lo);
            }
            let c = self.src[self.pos];
            match c {
                b'"' => break,
                b'\\' => self.escape(sk, true),
                b'\r' if self.at(self.pos + 1) != b'\n' => {
                    self.err_at(self.pos, self.pos + 1, "bare CR not allowed in string");
                    self.pos += 1;
                }
                _ => {
                    if sk == StrKind::Byte && c >= 0x80 {
                        self.err_at(self.pos, self.pos + 1, "non-ASCII character in byte string literal");
                    }
                    self.pos += 1;
                }
            }
        }
        self.pos += 1;
        self.finish_lit(kind, lo)
    }

    /// `r#*"..."#*` from `start` (the first `#` or `"`). None if this isn't
    /// a raw string after all (`r#ident`, or `r` followed by `#` and
    /// something else).
    fn raw_string(&mut self, lo: usize, start: usize, kind: T) -> Option<Token> {
        let mut i = start;
        let mut hashes = 0;
        while self.at(i) == b'#' {
            hashes += 1;
            i += 1;
        }
        if self.at(i) != b'"' {
            return None;
        }
        if hashes > 255 {
            self.err_at(lo, i, "too many `#` symbols: raw strings may be delimited by up to 255 `#` symbols");
        }
        i += 1;
        loop {
            if i >= self.src.len() {
                self.pos = i;
                self.err_at(lo, start + hashes + 1, "unterminated raw string");
                return Some(self.tok(kind, lo));
            }
            if self.src[i] == b'"' {
                let mut n = 0;
                while n < hashes && self.at(i + 1 + n) == b'#' {
                    n += 1;
                }
                if n == hashes {
                    self.pos = i + 1 + hashes;
                    break;
                }
            }
            if self.src[i] == b'\r' && self.at(i + 1) != b'\n' {
                self.err_at(i, i + 1, "bare CR not allowed in raw string");
            }
            if kind == T::RawByteStr && self.src[i] >= 0x80 {
                self.err_at(i, i + 1, "non-ASCII character in raw byte string literal");
            }
            i += 1;
        }
        Some(self.finish_lit(kind, lo))
    }

    /// Scans a literal's suffix and checks it.
    fn finish_lit(&mut self, kind: T, lo: usize) -> Token {
        let s = self.pos;
        if is_ident_start(self.at(self.pos)) {
            while is_ident_continue(self.at(self.pos)) {
                self.pos += 1;
            }
        }
        let suffix = &self.src[s..self.pos];
        let ok = match kind {
            T::Int => suffix.is_empty() || int_suffix(suffix) || suffix == b"f32" || suffix == b"f64",
            T::Float => suffix.is_empty() || suffix == b"f32" || suffix == b"f64",
            _ => suffix.is_empty(),
        };
        if !ok {
            self.err_at(s, self.pos, "invalid suffix for literal");
        }
        let mut t = self.tok(kind, lo);
        t.suffix_len = (self.pos - s).min(255) as u8;
        t
    }

    fn number(&mut self, lo: usize) -> Token {
        let c1 = self.at(lo + 1);
        if self.src[lo] == b'0' && (c1 == b'x' || c1 == b'o' || c1 == b'b') {
            self.pos = lo + 2;
            let base: u32 = match c1 {
                b'x' => 16,
                b'o' => 8,
                _ => 2,
            };
            let mut digits = 0;
            loop {
                let d = self.at(self.pos);
                if d == b'_' {
                    self.pos += 1;
                } else if base == 16 && d.is_ascii_hexdigit() {
                    digits += 1;
                    self.pos += 1;
                } else if base != 16 && d.is_ascii_digit() {
                    if (d - b'0') as u32 >= base {
                        self.err_at(self.pos, self.pos + 1, if base == 2 {
                            "invalid digit for a base 2 literal"
                        } else {
                            "invalid digit for a base 8 literal"
                        });
                    }
                    digits += 1;
                    self.pos += 1;
                } else {
                    break;
                }
            }
            if digits == 0 {
                self.err_at(lo, self.pos, "no valid digits found for number");
            }
            let t = self.finish_lit(T::Int, lo);
            if t.suffix_len > 0 {
                let s = &self.src[self.pos - t.suffix_len as usize..self.pos];
                if s == b"f32" || s == b"f64" {
                    self.err_at(lo, self.pos, "binary, octal and hex float literals are not supported");
                }
            }
            return t;
        }
        self.pos = lo;
        self.digits();
        let mut kind = T::Int;
        // a fraction: `1.5`, or `1.` when no field, method or range follows
        if self.at(self.pos) == b'.' {
            let n = self.at(self.pos + 1);
            if n.is_ascii_digit() {
                self.pos += 1;
                self.digits();
                kind = T::Float;
            } else if n != b'.' && !is_ident_start(n) {
                self.pos += 1;
                return self.tok(T::Float, lo);
            }
        }
        let e = self.at(self.pos);
        if e == b'e' || e == b'E' {
            let mut i = self.pos + 1;
            if self.at(i) == b'+' || self.at(i) == b'-' {
                i += 1;
            }
            while self.at(i) == b'_' {
                i += 1;
            }
            if self.at(i).is_ascii_digit() {
                self.pos = i;
                self.digits();
                kind = T::Float;
            } else if i > self.pos + 1 {
                self.pos = i;
                self.err_at(lo, self.pos, "expected at least one digit in exponent");
                kind = T::Float;
            }
        }
        self.finish_lit(kind, lo)
    }

    fn digits(&mut self) {
        loop {
            let d = self.at(self.pos);
            if d.is_ascii_digit() || d == b'_' {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    /// Skips tokens until the delimiters open on `stack` have closed: the
    /// item-header pass uses it to step over a function body. Lexical
    /// errors inside are dropped; they are reported when the body itself
    /// is parsed. Returns the end offset of the last token.
    pub fn skip_group(&mut self, stack: &mut Vec<T>) -> u32 {
        let quiet = self.diags.len();
        loop {
            let t = self.next();
            if t.kind == T::Eof || delim_step(stack, t.kind) {
                self.diags.truncate(quiet);
                return t.hi;
            }
        }
    }
}

/// One token of a skipped group: openers push, a closer pops to its
/// opener (closing any unclosed openers above it; a closer with no opener
/// is ignored). True when the outermost group has closed.
pub fn delim_step(stack: &mut Vec<T>, k: T) -> bool {
    match k {
        T::OpenParen | T::OpenBrace | T::OpenBracket => stack.push(k),
        T::CloseParen | T::CloseBrace | T::CloseBracket => {
            let open = match k {
                T::CloseParen => T::OpenParen,
                T::CloseBracket => T::OpenBracket,
                _ => T::OpenBrace,
            };
            if let Some(i) = stack.iter().rposition(|&o| o == open) {
                stack.truncate(i);
                return stack.is_empty();
            }
        }
        _ => {}
    }
    false
}

pub fn int_suffix(s: &[u8]) -> bool {
    matches!(
        s,
        b"u8" | b"u16" | b"u32" | b"u64" | b"u128" | b"usize" | b"i8" | b"i16" | b"i32" | b"i64" | b"i128" | b"isize"
    )
}
