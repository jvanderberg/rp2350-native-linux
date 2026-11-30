//! `str` methods that need no closures or iterators, as a trait in the
//! prelude (rsc has `len`, `is_empty` and `as_bytes` built in).

use super::option::Option::{self, None, Some};
use super::result::Result;
use super::fmt;
use super::intrinsics::{char_from_u32_unchecked, str_from_utf8_unchecked};
use super::iter::{DoubleEndedIterator, ExactSizeIterator, Iterator};
use super::slice::SliceCloneExt;
use super::string::String;
use super::vec::Vec;

/// A type parsed from a string (`str::parse`); the integers' and floats'
/// are in std::num, char's in std::char.
pub trait FromStr: Sized {
    type Err;
    fn from_str(s: &str) -> Result<Self, Self::Err>;
}

/// G50: why a bool didn't parse: core's (a unit struct; its message,
/// padded as a str's).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ParseBoolError;

impl fmt::Display for ParseBoolError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.pad("provided string was not `true` or `false`")
    }
}

/// core's: exactly "true" or "false".
impl FromStr for bool {
    type Err = ParseBoolError;
    fn from_str(s: &str) -> Result<bool, ParseBoolError> {
        if s == "true" {
            Result::Ok(true)
        } else if s == "false" {
            Result::Ok(false)
        } else {
            Result::Err(ParseBoolError)
        }
    }
}

/// The char ending at byte `end` of valid UTF-8, and its length.
pub fn decode_before(b: &[u8], end: usize) -> (u32, usize) {
    let mut i = end - 1;
    while b[i] & 0xC0 == 0x80 {
        i -= 1;
    }
    (decode_at(b, i).0, end - i)
}

/// The char starting at byte `i` of valid UTF-8, and its length.
pub fn decode_at(b: &[u8], i: usize) -> (u32, usize) {
    let x = b[i] as u32;
    if x < 0x80 {
        (x, 1)
    } else if x < 0xE0 {
        (((x & 0x1F) << 6) | (b[i + 1] as u32 & 0x3F), 2)
    } else if x < 0xF0 {
        (((x & 0x0F) << 12) | ((b[i + 1] as u32 & 0x3F) << 6) | (b[i + 2] as u32 & 0x3F), 3)
    } else {
        let y = ((x & 0x07) << 18) | ((b[i + 1] as u32 & 0x3F) << 12) | ((b[i + 2] as u32 & 0x3F) << 6);
        (y | (b[i + 3] as u32 & 0x3F), 4)
    }
}

/// Why bytes aren't UTF-8 (core's): the valid prefix's length, and the
/// bad sequence's length (None when the input ends inside it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Utf8Error {
    valid_up_to: usize,
    error_len: Option<u8>,
}

impl Utf8Error {
    pub fn valid_up_to(&self) -> usize {
        self.valid_up_to
    }

    pub fn error_len(&self) -> Option<usize> {
        match self.error_len {
            Some(n) => Some(n as usize),
            None => None,
        }
    }
}

impl fmt::Display for Utf8Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.error_len {
            Some(n) => write!(f, "invalid utf-8 sequence of {} bytes from index {}", n, self.valid_up_to),
            None => write!(f, "incomplete utf-8 byte sequence from index {}", self.valid_up_to),
        }
    }
}

/// The first sequence of `b` that isn't UTF-8 (core's run_utf8_validation:
/// no overlong forms, surrogates or chars past U+10FFFF).
pub fn utf8_error(b: &[u8]) -> Option<Utf8Error> {
    let n = b.len();
    let mut i = 0;
    while i < n {
        let x = b[i];
        if x < 0x80 {
            i += 1;
            continue;
        }
        let (w, lo, hi) = if x >= 0xC2 && x <= 0xDF {
            (2, 0x80, 0xBF)
        } else if x == 0xE0 {
            (3, 0xA0, 0xBF)
        } else if (x >= 0xE1 && x <= 0xEC) || x == 0xEE || x == 0xEF {
            (3, 0x80, 0xBF)
        } else if x == 0xED {
            (3, 0x80, 0x9F)
        } else if x == 0xF0 {
            (4, 0x90, 0xBF)
        } else if x >= 0xF1 && x <= 0xF3 {
            (4, 0x80, 0xBF)
        } else if x == 0xF4 {
            (4, 0x80, 0x8F)
        } else {
            return Some(Utf8Error { valid_up_to: i, error_len: Some(1) });
        };
        let mut k = 1;
        while k < w {
            if i + k >= n {
                return Some(Utf8Error { valid_up_to: i, error_len: None });
            }
            let y = b[i + k];
            let bad = if k == 1 { y < lo || y > hi } else { y & 0xC0 != 0x80 };
            if bad {
                return Some(Utf8Error { valid_up_to: i, error_len: Some(k as u8) });
            }
            k += 1;
        }
        i += w;
    }
    None
}

/// Whether `b` is UTF-8.
pub fn is_utf8(b: &[u8]) -> bool {
    utf8_error(b).is_none()
}

/// `std::str::from_utf8`.
pub fn from_utf8(v: &[u8]) -> Result<&str, Utf8Error> {
    match utf8_error(v) {
        None => Result::Ok(unsafe { str_from_utf8_unchecked(v) }),
        Some(e) => Result::Err(e),
    }
}

/// Whether `p` occurs in `s` at byte `at` (`at + p.len() <= s.len()`).
fn matches_at(s: &[u8], p: &[u8], at: usize) -> bool {
    for i in 0..p.len() {
        if s[at + i] != p[i] {
            return false;
        }
    }
    true
}

/// char::is_whitespace (Unicode White_Space).
pub fn is_whitespace(c: u32) -> bool {
    match c {
        0x09..=0x0D | 0x20 | 0x85 | 0xA0 | 0x1680 | 0x2000..=0x200A | 0x2028 | 0x2029 | 0x202F | 0x205F | 0x3000 => true,
        _ => false,
    }
}

fn ascii_case(s: &str, upper: bool) -> String {
    let mut r = String::from(s);
    let v = unsafe { r.as_mut_vec() }.as_mut_slice();
    for i in 0..v.len() {
        let b = v[i];
        if upper && b >= b'a' && b <= b'z' {
            v[i] = b - 32;
        } else if !upper && b >= b'A' && b <= b'Z' {
            v[i] = b + 32;
        }
    }
    r
}

pub fn is_char_boundary(s: &str, index: usize) -> bool {
    if index == 0 || index == s.len() {
        return true;
    }
    index < s.len() && s.as_bytes()[index] & 0xC0 != 0x80
}

pub fn trim_start(s: &str) -> &str {
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        let (c, n) = decode_at(b, i);
        if !is_whitespace(c) {
            break;
        }
        i += n;
    }
    &s[i..]
}

pub fn trim_end(s: &str) -> &str {
    let b = s.as_bytes();
    let mut end = b.len();
    while end > 0 {
        let (c, n) = decode_before(b, end);
        if !is_whitespace(c) {
            break;
        }
        end -= n;
    }
    &s[..end]
}

fn eq_ignore_ascii_case(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    for i in 0..a.len() {
        let (mut x, mut y) = (a[i], b[i]);
        if x >= b'A' && x <= b'Z' {
            x += 32;
        }
        if y >= b'A' && y <= b'Z' {
            y += 32;
        }
        if x != y {
            return false;
        }
    }
    true
}

fn repeat(s: &str, n: usize) -> String {
    let mut r = String::with_capacity(s.len() * n);
    for _ in 0..n {
        r.push_str(s);
    }
    r
}

/// What the searching methods take: a char, a `&str` (also `&String` and
/// `&&str`, which coerced to `&str` before these were generic) or an
/// `FnMut(char) -> bool`, called once per char in the order rustc calls
/// it. A char pattern gives `__rsc_hit`; a `&str` one overrides `__rsc_at`
/// and `__rsc_back`.
pub trait Pattern: Sized {
    fn __rsc_hit(&mut self, c: char) -> bool {
        let _ = c;
        false
    }

    /// The length of the match starting at byte `i` and ending by `hi`
    /// (char boundaries, `i <= hi`), if there is one.
    fn __rsc_at(&mut self, s: &str, i: usize, hi: usize) -> Option<usize> {
        if i < hi {
            let (c, n) = decode_at(s.as_bytes(), i);
            if self.__rsc_hit(unsafe { char_from_u32_unchecked(c) }) {
                return Some(n);
            }
        }
        None
    }

    /// The length of the match ending at byte `i` and starting from `lo`.
    fn __rsc_back(&mut self, s: &str, lo: usize, i: usize) -> Option<usize> {
        if i > lo {
            let (c, n) = decode_before(s.as_bytes(), i);
            if self.__rsc_hit(unsafe { char_from_u32_unchecked(c) }) {
                return Some(n);
            }
        }
        None
    }

    /// The match's length in bytes when it's fixed (replace's capacity).
    fn __rsc_len(&self) -> Option<usize> {
        None
    }
}

/// The patterns that search the same from both ends (rustc's
/// DoubleEndedSearcher): the char ones. Split and RSplit are
/// DoubleEndedIterators over these, and trim_matches takes them.
pub trait CharPattern: Pattern {}

impl Pattern for char {
    fn __rsc_hit(&mut self, c: char) -> bool {
        c == *self
    }
    fn __rsc_len(&self) -> Option<usize> {
        Some(CharExt::len_utf8(*self))
    }
}

impl CharPattern for char {}

/// G25: a closure or fn item (`char::is_whitespace`), called once per
/// char tried, as core's CharPredicateSearcher.
impl<F: FnMut(char) -> bool> Pattern for F {
    fn __rsc_hit(&mut self, c: char) -> bool {
        self(c)
    }
}

impl<F: FnMut(char) -> bool> CharPattern for F {}

/// The char at byte `i`, if `i` isn't the end, and its length.
fn char_at(s: &str, i: usize) -> Option<(char, usize)> {
    if i >= s.len() {
        return None;
    }
    let (c, n) = decode_at(s.as_bytes(), i);
    Some((unsafe { char_from_u32_unchecked(c) }, n))
}

/// The string-like patterns' text (rustc's `&str`, `&String` and `&&str`
/// patterns, as one impl).
pub trait StrLike {
    fn __rsc_str(&self) -> &str;
}

impl StrLike for str {
    fn __rsc_str(&self) -> &str {
        self
    }
}

impl StrLike for String {
    fn __rsc_str(&self) -> &str {
        self.as_str()
    }
}

impl StrLike for &str {
    fn __rsc_str(&self) -> &str {
        self
    }
}

/// The `&str` pattern's match at `i` (ending by `hi`) and ending at `i`.
fn str_at(s: &str, p: &str, i: usize, hi: usize) -> Option<usize> {
    if p.len() <= hi - i && matches_at(s.as_bytes(), p.as_bytes(), i) { Some(p.len()) } else { None }
}

fn str_back(s: &str, p: &str, lo: usize, i: usize) -> Option<usize> {
    if p.len() <= i - lo && matches_at(s.as_bytes(), p.as_bytes(), i - p.len()) { Some(p.len()) } else { None }
}

// core's three string patterns, each its own impl (a blanket one over
// `&T` would overlap the closures' for `&F`, as rustc says too).
impl<'b> Pattern for &'b str {
    fn __rsc_at(&mut self, s: &str, i: usize, hi: usize) -> Option<usize> {
        str_at(s, *self, i, hi)
    }
    fn __rsc_back(&mut self, s: &str, lo: usize, i: usize) -> Option<usize> {
        str_back(s, *self, lo, i)
    }
    fn __rsc_len(&self) -> Option<usize> {
        Some(self.len())
    }
}

impl<'b> Pattern for &'b String {
    fn __rsc_at(&mut self, s: &str, i: usize, hi: usize) -> Option<usize> {
        str_at(s, self.as_str(), i, hi)
    }
    fn __rsc_back(&mut self, s: &str, lo: usize, i: usize) -> Option<usize> {
        str_back(s, self.as_str(), lo, i)
    }
    fn __rsc_len(&self) -> Option<usize> {
        Some(self.len())
    }
}

impl<'b, 'c> Pattern for &'c &'b str {
    fn __rsc_at(&mut self, s: &str, i: usize, hi: usize) -> Option<usize> {
        str_at(s, **self, i, hi)
    }
    fn __rsc_back(&mut self, s: &str, lo: usize, i: usize) -> Option<usize> {
        str_back(s, **self, lo, i)
    }
    fn __rsc_len(&self) -> Option<usize> {
        Some(self.len())
    }
}

/// A pattern's matches in `s[lo..hi]`, from either end (rustc's Searcher
/// and ReverseSearcher; the ends close in as matches are taken). Matches
/// start and end on char boundaries; an empty `&str` matches at each one.
pub struct Search<'a, P> {
    s: &'a str,
    pat: P,
    lo: usize,
    hi: usize,
    done: bool,
}

impl<'a, P: Pattern> Search<'a, P> {
    fn new(s: &'a str, pat: P) -> Search<'a, P> {
        Search { s, pat, lo: 0, hi: s.len(), done: false }
    }

    fn next(&mut self) -> Option<(usize, usize)> {
        let mut i = self.lo;
        while !self.done {
            if let Some(n) = self.pat.__rsc_at(self.s, i, self.hi) {
                if n > 0 {
                    self.lo = i + n;
                } else if i < self.hi {
                    self.lo = i + decode_at(self.s.as_bytes(), i).1;
                } else {
                    self.done = true;
                }
                return Some((i, i + n));
            }
            if i >= self.hi {
                self.done = true;
            } else {
                i += decode_at(self.s.as_bytes(), i).1;
            }
        }
        None
    }

    fn next_back(&mut self) -> Option<(usize, usize)> {
        let mut i = self.hi;
        while !self.done {
            if let Some(n) = self.pat.__rsc_back(self.s, self.lo, i) {
                if n > 0 {
                    self.hi = i - n;
                } else if i > self.lo {
                    self.hi = i - decode_before(self.s.as_bytes(), i).1;
                } else {
                    self.done = true;
                }
                return Some((i - n, i));
            }
            if i <= self.lo {
                self.done = true;
            } else {
                i -= decode_before(self.s.as_bytes(), i).1;
            }
        }
        None
    }
}

/// `str::chars`: rustc's, by the UTF-8 left (`size_hint` its
/// `((len + 3) / 4, Some(len))`).
#[derive(Clone)]
pub struct Chars<'a> {
    s: &'a str,
}

impl<'a> Chars<'a> {
    pub fn as_str(&self) -> &'a str {
        self.s
    }
}

impl<'a> Iterator for Chars<'a> {
    type Item = char;
    fn next(&mut self) -> Option<char> {
        match char_at(self.s, 0) {
            Some((c, n)) => {
                self.s = &self.s[n..];
                Some(c)
            }
            None => None,
        }
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        ((self.s.len() + 3) / 4, Some(self.s.len()))
    }
}

impl<'a> DoubleEndedIterator for Chars<'a> {
    fn next_back(&mut self) -> Option<char> {
        let n = self.s.len();
        if n == 0 {
            return None;
        }
        let (c, w) = decode_before(self.s.as_bytes(), n);
        self.s = &self.s[..n - w];
        Some(unsafe { char_from_u32_unchecked(c) })
    }
}

/// `str::char_indices`: each char with its byte offset.
#[derive(Clone)]
pub struct CharIndices<'a> {
    front: usize,
    iter: Chars<'a>,
}

impl<'a> CharIndices<'a> {
    pub fn as_str(&self) -> &'a str {
        self.iter.s
    }
}

impl<'a> Iterator for CharIndices<'a> {
    type Item = (usize, char);
    fn next(&mut self) -> Option<(usize, char)> {
        let before = self.iter.s.len();
        match self.iter.next() {
            Some(c) => {
                let i = self.front;
                self.front += before - self.iter.s.len();
                Some((i, c))
            }
            None => None,
        }
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.iter.size_hint()
    }
}

impl<'a> DoubleEndedIterator for CharIndices<'a> {
    fn next_back(&mut self) -> Option<(usize, char)> {
        match self.iter.next_back() {
            Some(c) => Some((self.front + self.iter.s.len(), c)),
            None => None,
        }
    }
}

/// `str::bytes`: the slice iterator's bytes, copied.
#[derive(Clone)]
pub struct Bytes<'a> {
    iter: super::slice::Iter<'a, u8>,
}

impl<'a> Iterator for Bytes<'a> {
    type Item = u8;
    fn __rsc_spec() -> u8 {
        3
    }
    fn next(&mut self) -> Option<u8> {
        match self.iter.next() {
            Some(b) => Some(*b),
            None => None,
        }
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.iter.size_hint()
    }
}

impl<'a> DoubleEndedIterator for Bytes<'a> {
    fn next_back(&mut self) -> Option<u8> {
        match self.iter.next_back() {
            Some(b) => Some(*b),
            None => None,
        }
    }
}

impl<'a> ExactSizeIterator for Bytes<'a> {}

/// A line without its `\n` or `\r\n` (rustc's LinesMap).
fn strip_newline(l: &str) -> &str {
    let b = l.as_bytes();
    let n = b.len();
    if n > 0 && b[n - 1] == b'\n' {
        if n > 1 && b[n - 2] == b'\r' { &l[..n - 2] } else { &l[..n - 1] }
    } else {
        l
    }
}

/// `str::lines`: split after each `\n` (no empty last line), each line
/// without its `\n` or `\r\n`.
#[derive(Clone)]
pub struct Lines<'a> {
    rest: &'a str,
}

impl<'a> Iterator for Lines<'a> {
    type Item = &'a str;
    fn next(&mut self) -> Option<&'a str> {
        let b = self.rest.as_bytes();
        if b.len() == 0 {
            return None;
        }
        let mut i = 0;
        while i < b.len() && b[i] != b'\n' {
            i += 1;
        }
        let end = if i < b.len() { i + 1 } else { i };
        let l = &self.rest[..end];
        self.rest = &self.rest[end..];
        Some(strip_newline(l))
    }
}

impl<'a> DoubleEndedIterator for Lines<'a> {
    fn next_back(&mut self) -> Option<&'a str> {
        let b = self.rest.as_bytes();
        let n = b.len();
        if n == 0 {
            return None;
        }
        // the start of the last line: after the `\n` before its end
        let mut i = if b[n - 1] == b'\n' { n - 1 } else { n };
        while i > 0 && b[i - 1] != b'\n' {
            i -= 1;
        }
        let l = &self.rest[i..];
        self.rest = &self.rest[..i];
        Some(strip_newline(l))
    }
}

/// `str::split_whitespace`: the runs of non-whitespace chars.
#[derive(Clone)]
pub struct SplitWhitespace<'a> {
    rest: &'a str,
}

impl<'a> Iterator for SplitWhitespace<'a> {
    type Item = &'a str;
    fn next(&mut self) -> Option<&'a str> {
        let s = trim_start(self.rest);
        if s.len() == 0 {
            self.rest = s;
            return None;
        }
        let b = s.as_bytes();
        let mut i = 0;
        while i < b.len() {
            let (c, n) = decode_at(b, i);
            if is_whitespace(c) {
                break;
            }
            i += n;
        }
        self.rest = &s[i..];
        Some(&s[..i])
    }
}

impl<'a> DoubleEndedIterator for SplitWhitespace<'a> {
    fn next_back(&mut self) -> Option<&'a str> {
        let s = trim_end(self.rest);
        if s.len() == 0 {
            self.rest = s;
            return None;
        }
        let b = s.as_bytes();
        let mut i = b.len();
        while i > 0 {
            let (c, n) = decode_before(b, i);
            if is_whitespace(c) {
                break;
            }
            i -= n;
        }
        self.rest = &s[..i];
        Some(&s[i..])
    }
}

/// `str::split`: the pieces between the matches (rustc's SplitInternal,
/// trailing empty piece allowed).
pub struct Split<'a, P> {
    start: usize,
    end: usize,
    m: Search<'a, P>,
    finished: bool,
    /// core's allow_trailing_empty (false for split_inclusive)
    trailing: bool,
    /// split_inclusive's: each piece keeps its match
    inclusive: bool,
}

impl<'a, P: Pattern> Split<'a, P> {
    /// The rest as one piece, once.
    fn get_end(&mut self) -> Option<&'a str> {
        if self.finished {
            return None;
        }
        self.finished = true;
        if self.trailing || self.end > self.start { Some(&self.m.s[self.start..self.end]) } else { None }
    }
}

impl<'a, P: Pattern> Iterator for Split<'a, P> {
    type Item = &'a str;
    fn next(&mut self) -> Option<&'a str> {
        if self.finished {
            return None;
        }
        match self.m.next() {
            Some((a, b)) => {
                let piece = &self.m.s[self.start..if self.inclusive { b } else { a }];
                self.start = b;
                Some(piece)
            }
            None => self.get_end(),
        }
    }
}

impl<'a, P: Pattern> Split<'a, P> {
    fn back(&mut self) -> Option<&'a str> {
        if self.finished {
            return None;
        }
        if !self.trailing {
            // core's: an empty last piece is skipped, once
            self.trailing = true;
            match self.back() {
                Some(p) if p.len() > 0 => return Some(p),
                _ => {
                    if self.finished {
                        return None;
                    }
                }
            }
        }
        match self.m.next_back() {
            Some((a, b)) => {
                let piece = &self.m.s[b..self.end];
                self.end = if self.inclusive { b } else { a };
                Some(piece)
            }
            None => {
                self.finished = true;
                Some(&self.m.s[self.start..self.end])
            }
        }
    }
}

impl<'a, P: CharPattern> DoubleEndedIterator for Split<'a, P> {
    fn next_back(&mut self) -> Option<&'a str> {
        self.back()
    }
}

/// `str::rsplit`: split's pieces from the end.
pub struct RSplit<'a, P> {
    inner: Split<'a, P>,
}

impl<'a, P: Pattern> Iterator for RSplit<'a, P> {
    type Item = &'a str;
    fn next(&mut self) -> Option<&'a str> {
        self.inner.back()
    }
}

impl<'a, P: CharPattern> DoubleEndedIterator for RSplit<'a, P> {
    fn next_back(&mut self) -> Option<&'a str> {
        self.inner.next()
    }
}

/// G55: `str::escape_default`'s: each char as `char::escape_default`
/// (`\t \r \n \\ \' \"` escaped, 0x20..=0x7e as is, the rest as
/// `\u{hex}`), as an iterator of chars and as Display (core's FlatMap:
/// its size_hint, and Display one char at a time).
#[derive(Clone)]
pub struct EscapeDefault<'a> {
    chars: Chars<'a>,
    buf: [u8; 10],
    pos: usize,
    len: usize,
}

/// `c`'s escape into `buf`, its length.
fn escape_char(c: char, buf: &mut [u8; 10]) -> usize {
    let x = c as u32;
    let e = match c {
        '\t' => b't',
        '\r' => b'r',
        '\n' => b'n',
        '\\' | '\'' | '"' => x as u8,
        _ => 0,
    };
    if e != 0 {
        buf[0] = b'\\';
        buf[1] = e;
        return 2;
    }
    if x >= 0x20 && x <= 0x7e {
        buf[0] = x as u8;
        return 1;
    }
    buf[0] = b'\\';
    buf[1] = b'u';
    buf[2] = b'{';
    let mut n = 3;
    let mut sh = 20;
    while sh > 0 && (x >> sh) & 0xF == 0 {
        sh -= 4;
    }
    loop {
        let d = ((x >> sh) & 0xF) as u8;
        buf[n] = if d < 10 { b'0' + d } else { b'a' + d - 10 };
        n += 1;
        if sh == 0 {
            break;
        }
        sh -= 4;
    }
    buf[n] = b'}';
    n + 1
}

impl<'a> Iterator for EscapeDefault<'a> {
    type Item = char;
    fn next(&mut self) -> Option<char> {
        if self.pos == self.len {
            match self.chars.next() {
                Some(c) => {
                    self.len = escape_char(c, &mut self.buf);
                    self.pos = 0;
                }
                None => return None,
            }
        }
        self.pos += 1;
        Some(self.buf[self.pos - 1] as char)
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        let r = self.len - self.pos;
        if self.chars.as_str().len() == 0 { (r, Some(r)) } else { (r, None) }
    }
}

impl<'a> fmt::Display for EscapeDefault<'a> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut it = self.clone();
        while let Some(c) = it.next() {
            let b = [c as u8];
            f.write_str(unsafe { str_from_utf8_unchecked(&b) })?;
        }
        fmt::Result::Ok(())
    }
}

/// `str::split_inclusive`'s.
pub struct SplitInclusive<'a, P> {
    inner: Split<'a, P>,
}

impl<'a, P: Pattern> Iterator for SplitInclusive<'a, P> {
    type Item = &'a str;
    fn next(&mut self) -> Option<&'a str> {
        self.inner.next()
    }
}

impl<'a, P: CharPattern> DoubleEndedIterator for SplitInclusive<'a, P> {
    fn next_back(&mut self) -> Option<&'a str> {
        self.inner.back()
    }
}

/// `str::matches`'s: the matched text, in turn.
pub struct Matches<'a, P> {
    m: Search<'a, P>,
}

impl<'a, P: Pattern> Iterator for Matches<'a, P> {
    type Item = &'a str;
    fn next(&mut self) -> Option<&'a str> {
        match self.m.next() {
            Some((a, b)) => Some(&self.m.s[a..b]),
            None => None,
        }
    }
}

impl<'a, P: CharPattern> DoubleEndedIterator for Matches<'a, P> {
    fn next_back(&mut self) -> Option<&'a str> {
        match self.m.next_back() {
            Some((a, b)) => Some(&self.m.s[a..b]),
            None => None,
        }
    }
}

/// `str::splitn`: at most `n` pieces, the last the rest.
pub struct SplitN<'a, P> {
    iter: Split<'a, P>,
    count: usize,
}

impl<'a, P: Pattern> Iterator for SplitN<'a, P> {
    type Item = &'a str;
    fn next(&mut self) -> Option<&'a str> {
        match self.count {
            0 => None,
            1 => {
                self.count = 0;
                self.iter.get_end()
            }
            _ => {
                self.count -= 1;
                self.iter.next()
            }
        }
    }
}

/// The methods forward to the free functions above, which std-lite calls
/// directly (under rustc, str's inherent methods would shadow these).
pub trait StrExt: StrLike {
    fn is_char_boundary(&self, index: usize) -> bool {
        let s = self.__rsc_str();
        is_char_boundary(s, index)
    }

    fn starts_with<P: Pattern>(&self, mut pat: P) -> bool {
        let s = self.__rsc_str();
        pat.__rsc_at(s, 0, s.len()).is_some()
    }

    fn ends_with<P: Pattern>(&self, mut pat: P) -> bool {
        let s = self.__rsc_str();
        pat.__rsc_back(s, 0, s.len()).is_some()
    }

    fn find<P: Pattern>(&self, pat: P) -> Option<usize> {
        let s = self.__rsc_str();
        match Search::new(s, pat).next() {
            Some((a, _)) => Some(a),
            None => None,
        }
    }

    fn rfind<P: Pattern>(&self, pat: P) -> Option<usize> {
        let s = self.__rsc_str();
        match Search::new(s, pat).next_back() {
            Some((a, _)) => Some(a),
            None => None,
        }
    }

    fn contains<P: Pattern>(&self, pat: P) -> bool {
        let s = self.__rsc_str();
        Search::new(s, pat).next().is_some()
    }

    fn chars(&self) -> Chars<'_> {
        let s = self.__rsc_str();
        Chars { s: s }
    }

    fn char_indices(&self) -> CharIndices<'_> {
        let s = self.__rsc_str();
        CharIndices { front: 0, iter: Chars { s: s } }
    }

    fn bytes(&self) -> Bytes<'_> {
        let s = self.__rsc_str();
        Bytes { iter: super::slice::SliceExt::iter(s.as_bytes()) }
    }

    fn lines(&self) -> Lines<'_> {
        let s = self.__rsc_str();
        Lines { rest: s }
    }

    fn split_whitespace(&self) -> SplitWhitespace<'_> {
        let s = self.__rsc_str();
        SplitWhitespace { rest: s }
    }

    fn split<P: Pattern>(&self, pat: P) -> Split<'_, P> {
        let s = self.__rsc_str();
        Split { start: 0, end: s.len(), m: Search::new(s, pat), finished: false, trailing: true, inclusive: false }
    }

    /// G40: pieces that keep their match, no empty last one.
    fn split_inclusive<P: Pattern>(&self, pat: P) -> SplitInclusive<'_, P> {
        let s = self.__rsc_str();
        SplitInclusive { inner: Split { start: 0, end: s.len(), m: Search::new(s, pat), finished: false, trailing: false, inclusive: true } }
    }

    /// G55: as `char::escape_default`, char by char.
    fn escape_default(&self) -> EscapeDefault<'_> {
        let s = self.__rsc_str();
        EscapeDefault { chars: Chars { s }, buf: [0u8; 10], pos: 0, len: 0 }
    }

    /// G40: each match.
    fn matches<P: Pattern>(&self, pat: P) -> Matches<'_, P> {
        let s = self.__rsc_str();
        Matches { m: Search::new(s, pat) }
    }

    fn rsplit<P: Pattern>(&self, pat: P) -> RSplit<'_, P> {
        let s = self.__rsc_str();
        RSplit { inner: StrExt::split(s, pat) }
    }

    fn splitn<P: Pattern>(&self, n: usize, pat: P) -> SplitN<'_, P> {
        let s = self.__rsc_str();
        SplitN { iter: StrExt::split(s, pat), count: n }
    }

    fn split_once<P: Pattern>(&self, delimiter: P) -> Option<(&str, &str)> {
        let s = self.__rsc_str();
        match Search::new(s, delimiter).next() {
            Some((a, b)) => Some((&s[..a], &s[b..])),
            None => None,
        }
    }

    fn strip_prefix<P: Pattern>(&self, mut prefix: P) -> Option<&str> {
        let s = self.__rsc_str();
        match prefix.__rsc_at(s, 0, s.len()) {
            Some(n) => Some(&s[n..]),
            None => None,
        }
    }

    fn strip_suffix<P: Pattern>(&self, mut suffix: P) -> Option<&str> {
        let s = self.__rsc_str();
        match suffix.__rsc_back(s, 0, s.len()) {
            Some(n) => Some(&s[..s.len() - n]),
            None => None,
        }
    }

    /// rustc's: from the first char that doesn't match to just after the
    /// last one; empty if every char matches.
    fn trim_matches<P: CharPattern>(&self, mut pat: P) -> &str {
        let s = self.__rsc_str();
        let b = s.as_bytes();
        let (mut i, mut j) = (0, 0);
        while i < b.len() {
            let (c, n) = decode_at(b, i);
            if !pat.__rsc_hit(unsafe { char_from_u32_unchecked(c) }) {
                j = i + n;
                break;
            }
            i += n;
        }
        if j == 0 {
            return "";
        }
        let mut k = b.len();
        while k > j {
            let (c, n) = decode_before(b, k);
            if !pat.__rsc_hit(unsafe { char_from_u32_unchecked(c) }) {
                j = k;
                break;
            }
            k -= n;
        }
        &s[i..j]
    }

    /// G67: core's: matches taken from the start while they follow on
    /// (an empty `&str` stops it: rustc's first reject).
    fn trim_start_matches<P: Pattern>(&self, mut pat: P) -> &str {
        let s = self.__rsc_str();
        let mut i = 0;
        while let Some(n) = pat.__rsc_at(s, i, s.len()) {
            if n == 0 {
                break;
            }
            i += n;
        }
        &s[i..]
    }

    /// As trim_start_matches, from the end.
    fn trim_end_matches<P: Pattern>(&self, mut pat: P) -> &str {
        let s = self.__rsc_str();
        let mut j = s.len();
        while let Some(n) = pat.__rsc_back(s, 0, j) {
            if n == 0 {
                break;
            }
            j -= n;
        }
        &s[..j]
    }

    /// alloc's: room for `self.len()` when a match is no longer than
    /// `to`, then each piece and `to` in turn.
    fn replace<P: Pattern>(&self, from: P, to: &str) -> String {
        let s = self.__rsc_str();
        let cap = match from.__rsc_len() {
            Some(n) if n <= to.len() => s.len(),
            _ => 0,
        };
        let mut r = String::with_capacity(cap);
        let mut m = Search::new(s, from);
        let mut last = 0;
        while let Some((a, b)) = m.next() {
            r.push_str(&s[last..a]);
            r.push_str(to);
            last = b;
        }
        r.push_str(&s[last..]);
        r
    }

    fn trim_start(&self) -> &str {
        let s = self.__rsc_str();
        trim_start(s)
    }

    fn trim_end(&self) -> &str {
        let s = self.__rsc_str();
        trim_end(s)
    }

    fn trim(&self) -> &str {
        let s = self.__rsc_str();
        trim_end(trim_start(s))
    }

    fn make_ascii_uppercase(&mut self);
    fn make_ascii_lowercase(&mut self);

    fn eq_ignore_ascii_case(&self, other: &str) -> bool {
        let s = self.__rsc_str();
        eq_ignore_ascii_case(s, other)
    }

    fn to_ascii_uppercase(&self) -> String {
        let s = self.__rsc_str();
        ascii_case(s, true)
    }

    fn to_ascii_lowercase(&self) -> String {
        let s = self.__rsc_str();
        ascii_case(s, false)
    }

    // No to_uppercase / to_lowercase until G65's Unicode tables (rsc6/std-g65,
    // after C's F0): an ASCII-only mapping printed "WöRLD" where rustc
    // prints "WÖRLD" (W2), and a wrong answer is worse than E0599.

    fn repeat(&self, n: usize) -> String {
        let s = self.__rsc_str();
        repeat(s, n)
    }

    fn to_owned(&self) -> String {
        let s = self.__rsc_str();
        String::from(s)
    }

    fn parse<F: FromStr>(&self) -> Result<F, F::Err> {
        let s = self.__rsc_str();
        F::from_str(s)
    }
}

impl StrExt for str {
    /// core's: each ASCII letter in place, through the bytes (UTF-8 stays
    /// valid: only bytes below 0x80 change).
    fn make_ascii_uppercase(&mut self) {
        SliceAsciiExt::make_ascii_uppercase(unsafe { &mut *(self as *mut str as *mut [u8]) })
    }

    fn make_ascii_lowercase(&mut self) {
        SliceAsciiExt::make_ascii_lowercase(unsafe { &mut *(self as *mut str as *mut [u8]) })
    }
}

// ---- 3.6: char's methods (G4: as a prelude trait) ----

/// rustc's char methods. The Unicode properties are rustc 1.97's own
/// (Unicode 16), as runs of code points from U+0080: lengths alternately
/// outside and inside the property, each a LEB128 varint (generated from
/// rustc's char methods, checked against them for every char).
pub trait CharExt: Sized {
    fn is_digit(self, radix: u32) -> bool;
    fn to_digit(self, radix: u32) -> Option<u32>;
    fn is_alphabetic(self) -> bool;
    fn is_numeric(self) -> bool;
    fn is_alphanumeric(self) -> bool;
    fn is_whitespace(self) -> bool;
    fn is_uppercase(self) -> bool;
    fn is_lowercase(self) -> bool;
    fn is_ascii(&self) -> bool;
    fn is_ascii_alphabetic(&self) -> bool;
    fn is_ascii_uppercase(&self) -> bool;
    fn is_ascii_lowercase(&self) -> bool;
    fn is_ascii_alphanumeric(&self) -> bool;
    fn is_ascii_digit(&self) -> bool;
    fn is_ascii_hexdigit(&self) -> bool;
    fn is_ascii_punctuation(&self) -> bool;
    fn is_ascii_graphic(&self) -> bool;
    fn is_ascii_whitespace(&self) -> bool;
    fn is_ascii_control(&self) -> bool;
    fn to_ascii_uppercase(&self) -> char;
    fn to_ascii_lowercase(&self) -> char;
    fn len_utf8(self) -> usize;
    fn from_digit(num: u32, radix: u32) -> Option<char>;
    fn from_u32(i: u32) -> Option<char>;
}

/// G37: u8's ASCII methods (core's are inherent), as the char ones.
pub trait U8Ext {
    fn is_ascii(&self) -> bool;
    fn is_ascii_alphabetic(&self) -> bool;
    fn is_ascii_uppercase(&self) -> bool;
    fn is_ascii_lowercase(&self) -> bool;
    fn is_ascii_alphanumeric(&self) -> bool;
    fn is_ascii_digit(&self) -> bool;
    fn is_ascii_hexdigit(&self) -> bool;
    fn is_ascii_punctuation(&self) -> bool;
    fn is_ascii_graphic(&self) -> bool;
    fn is_ascii_whitespace(&self) -> bool;
    fn is_ascii_control(&self) -> bool;
    fn to_ascii_uppercase(&self) -> u8;
    fn to_ascii_lowercase(&self) -> u8;
    fn eq_ignore_ascii_case(&self, other: &u8) -> bool;
    fn make_ascii_uppercase(&mut self);
    fn make_ascii_lowercase(&mut self);
}

impl U8Ext for u8 {
    fn is_ascii(&self) -> bool {
        CharExt::is_ascii(&(*self as char))
    }

    fn is_ascii_alphabetic(&self) -> bool {
        CharExt::is_ascii_alphabetic(&(*self as char))
    }

    fn is_ascii_uppercase(&self) -> bool {
        CharExt::is_ascii_uppercase(&(*self as char))
    }

    fn is_ascii_lowercase(&self) -> bool {
        CharExt::is_ascii_lowercase(&(*self as char))
    }

    fn is_ascii_alphanumeric(&self) -> bool {
        CharExt::is_ascii_alphanumeric(&(*self as char))
    }

    fn is_ascii_digit(&self) -> bool {
        CharExt::is_ascii_digit(&(*self as char))
    }

    fn is_ascii_hexdigit(&self) -> bool {
        CharExt::is_ascii_hexdigit(&(*self as char))
    }

    fn is_ascii_punctuation(&self) -> bool {
        CharExt::is_ascii_punctuation(&(*self as char))
    }

    fn is_ascii_graphic(&self) -> bool {
        CharExt::is_ascii_graphic(&(*self as char))
    }

    fn is_ascii_whitespace(&self) -> bool {
        CharExt::is_ascii_whitespace(&(*self as char))
    }

    fn is_ascii_control(&self) -> bool {
        CharExt::is_ascii_control(&(*self as char))
    }

    fn to_ascii_uppercase(&self) -> u8 {
        CharExt::to_ascii_uppercase(&(*self as char)) as u8
    }

    fn to_ascii_lowercase(&self) -> u8 {
        CharExt::to_ascii_lowercase(&(*self as char)) as u8
    }

    fn eq_ignore_ascii_case(&self, other: &u8) -> bool {
        U8Ext::to_ascii_lowercase(self) == U8Ext::to_ascii_lowercase(other)
    }

    fn make_ascii_uppercase(&mut self) {
        *self = U8Ext::to_ascii_uppercase(self);
    }

    fn make_ascii_lowercase(&mut self) {
        *self = U8Ext::to_ascii_lowercase(self);
    }
}

/// G37: [u8]'s ASCII methods (core's are inherent), u8's byte by byte;
/// the copies are core's (`to_vec`, then mapped in place).
pub trait SliceAsciiExt {
    fn is_ascii(&self) -> bool;
    fn eq_ignore_ascii_case(&self, other: &[u8]) -> bool;
    fn to_ascii_uppercase(&self) -> Vec<u8>;
    fn to_ascii_lowercase(&self) -> Vec<u8>;
    fn make_ascii_uppercase(&mut self);
    fn make_ascii_lowercase(&mut self);
}

impl SliceAsciiExt for [u8] {
    fn is_ascii(&self) -> bool {
        let mut i = 0;
        while i < self.len() {
            if self[i] >= 0x80 {
                return false;
            }
            i += 1;
        }
        true
    }

    fn eq_ignore_ascii_case(&self, other: &[u8]) -> bool {
        if self.len() != other.len() {
            return false;
        }
        let mut i = 0;
        while i < self.len() {
            if !U8Ext::eq_ignore_ascii_case(&self[i], &other[i]) {
                return false;
            }
            i += 1;
        }
        true
    }

    fn to_ascii_uppercase(&self) -> Vec<u8> {
        let mut v = SliceCloneExt::to_vec(self);
        SliceAsciiExt::make_ascii_uppercase(v.as_mut_slice());
        v
    }

    fn to_ascii_lowercase(&self) -> Vec<u8> {
        let mut v = SliceCloneExt::to_vec(self);
        SliceAsciiExt::make_ascii_lowercase(v.as_mut_slice());
        v
    }

    fn make_ascii_uppercase(&mut self) {
        let mut i = 0;
        while i < self.len() {
            U8Ext::make_ascii_uppercase(&mut self[i]);
            i += 1;
        }
    }

    fn make_ascii_lowercase(&mut self) {
        let mut i = 0;
        while i < self.len() {
            U8Ext::make_ascii_lowercase(&mut self[i]);
            i += 1;
        }
    }
}

/// Whether `c` (>= U+0080) is in the property `runs` encodes.
fn in_runs(c: u32, runs: &[u8]) -> bool {
    let mut pos = 0x80;
    let mut inside = false;
    let mut i = 0;
    while i < runs.len() {
        let mut l = 0u32;
        let mut shift = 0;
        loop {
            let b = runs[i];
            i += 1;
            l |= ((b & 0x7F) as u32) << shift;
            if b < 0x80 {
                break;
            }
            shift += 7;
        }
        pos += l;
        if c < pos {
            return inside;
        }
        inside = !inside;
    }
    false
}

impl CharExt for char {
    fn is_digit(self, radix: u32) -> bool {
        self.to_digit(radix).is_some()
    }

    /// rustc's, its radix assert included.
    fn to_digit(self, radix: u32) -> Option<u32> {
        assert!(radix >= 2 && radix <= 36, "to_digit: invalid radix -- radix must be in the range 2 to 36 inclusive");
        let c = self as u32;
        let mut digit = if c >= 48 { c - 48 } else { 0xFFFF_FFFF };
        if radix > 10 {
            if digit < 10 {
                return Some(digit);
            }
            let lc = c | 0x20;
            digit = if lc >= 97 { lc - 97 + 10 } else { 0xFFFF_FFFF };
        }
        if digit < radix { Some(digit) } else { None }
    }

    fn is_alphabetic(self) -> bool {
        let c = self as u32;
        if c < 0x80 { self.is_ascii_alphabetic() } else { in_runs(c, alphabetic_runs()) }
    }

    fn is_numeric(self) -> bool {
        let c = self as u32;
        if c < 0x80 { self.is_ascii_digit() } else { in_runs(c, numeric_runs()) }
    }

    fn is_alphanumeric(self) -> bool {
        self.is_alphabetic() || self.is_numeric()
    }

    fn is_whitespace(self) -> bool {
        is_whitespace(self as u32)
    }

    fn is_uppercase(self) -> bool {
        let c = self as u32;
        if c < 0x80 { self.is_ascii_uppercase() } else { in_runs(c, uppercase_runs()) }
    }

    fn is_lowercase(self) -> bool {
        let c = self as u32;
        if c < 0x80 { self.is_ascii_lowercase() } else { in_runs(c, lowercase_runs()) }
    }

    fn is_ascii(&self) -> bool {
        (*self as u32) < 0x80
    }

    fn is_ascii_alphabetic(&self) -> bool {
        self.is_ascii_uppercase() || self.is_ascii_lowercase()
    }

    fn is_ascii_uppercase(&self) -> bool {
        let c = *self as u32;
        c >= 0x41 && c <= 0x5A
    }

    fn is_ascii_lowercase(&self) -> bool {
        let c = *self as u32;
        c >= 0x61 && c <= 0x7A
    }

    fn is_ascii_alphanumeric(&self) -> bool {
        self.is_ascii_alphabetic() || self.is_ascii_digit()
    }

    fn is_ascii_digit(&self) -> bool {
        let c = *self as u32;
        c >= 0x30 && c <= 0x39
    }

    fn is_ascii_hexdigit(&self) -> bool {
        let c = *self as u32 | 0x20;
        self.is_ascii_digit() || c >= 0x61 && c <= 0x66
    }

    fn is_ascii_punctuation(&self) -> bool {
        let c = *self as u32;
        c >= 0x21 && c <= 0x2F || c >= 0x3A && c <= 0x40 || c >= 0x5B && c <= 0x60 || c >= 0x7B && c <= 0x7E
    }

    fn is_ascii_graphic(&self) -> bool {
        let c = *self as u32;
        c >= 0x21 && c <= 0x7E
    }

    /// rustc's: no U+000B.
    fn is_ascii_whitespace(&self) -> bool {
        let c = *self as u32;
        c == 0x20 || c == 0x09 || c == 0x0A || c == 0x0C || c == 0x0D
    }

    fn is_ascii_control(&self) -> bool {
        let c = *self as u32;
        c < 0x20 || c == 0x7F
    }

    fn to_ascii_uppercase(&self) -> char {
        if self.is_ascii_lowercase() { (*self as u8 - 32) as char } else { *self }
    }

    fn to_ascii_lowercase(&self) -> char {
        if self.is_ascii_uppercase() { (*self as u8 + 32) as char } else { *self }
    }

    fn len_utf8(self) -> usize {
        let c = self as u32;
        if c < 0x80 { 1 } else if c < 0x800 { 2 } else if c < 0x10000 { 3 } else { 4 }
    }

    /// G41: a scalar value (below the surrogates, or above them to
    /// U+10FFFF), as core's.
    fn from_u32(i: u32) -> Option<char> {
        if i < 0xD800 || (i >= 0xE000 && i <= 0x10FFFF) { Some(unsafe { char_from_u32_unchecked(i) }) } else { None }
    }

    /// rustc's (`char::from_digit`), its radix panic included.
    fn from_digit(num: u32, radix: u32) -> Option<char> {
        if radix > 36 {
            panic!("from_digit: radix is too high (maximum 36)")
        }
        if num < radix {
            let n = num as u8;
            Some(if n < 10 { (b'0' + n) as char } else { (b'a' + n - 10) as char })
        } else {
            None
        }
    }
}

fn alphabetic_runs() -> &'static [u8] {
    b"*\x01\x0a\x01\x04\x01\x05\x17\x01\x1f\x01\xca\x03\x04\x0c\x0e\x05\x07\x01\x01\x01V\x01\x1d\x12\x01\x02\x02\x04\x01\x01\x06\x01\x01\x03\x01\x01\x01\x14\x01S\x01\x8b\x01\x08\xa6\x01\x01&\x02\x01\x06)'\x0e\x01\x01\x01\x02\x01\x02\x01\x01\x08\x1b\x04\x04\x1d\x0b\x058\x01\x07\x0ef\x01\x08\x04\x08\x04\x03\x0a\x03\x02\x01\x100\x0de\x18!\x09\x02\x04\x01\x05\x18\x02\x13\x13\x19\x07\x0b\x05\x18\x01\x07\x07\x01\x08*\x0a\x0c\x03\x07\x06L\x01\x10\x01\x03\x04\x0f\x0d\x13\x01\x08\x02\x02\x02\x16\x01\x07\x01\x01\x03\x04\x03\x08\x02\x02\x02\x02\x01\x01\x08\x01\x04\x02\x01\x05\x0c\x02\x0a\x01\x04\x03\x01\x06\x04\x02\x02\x16\x01\x07\x01\x02\x01\x02\x01\x02\x04\x05\x04\x02\x02\x02\x04\x01\x07\x04\x01\x01\x11\x06\x0b\x03\x01\x09\x01\x03\x01\x16\x01\x07\x01\x02\x01\x05\x03\x09\x01\x03\x01\x02\x03\x01\x0f\x04\x15\x04\x04\x03\x01\x08\x02\x02\x02\x16\x01\x07\x01\x02\x01\x05\x03\x08\x02\x02\x02\x02\x09\x02\x04\x02\x01\x05\x0d\x01\x10\x02\x01\x06\x03\x03\x01\x04\x03\x02\x01\x01\x01\x02\x03\x02\x03\x03\x03\x0c\x04\x05\x03\x03\x01\x03\x03\x01\x06\x01(\x0d\x01\x03\x01\x17\x01\x10\x03\x08\x01\x03\x01\x03\x08\x02\x01\x03\x01\x02\x02\x04\x1c\x04\x01\x08\x01\x03\x01\x17\x01\x0a\x01\x05\x03\x08\x01\x03\x01\x03\x08\x02\x05\x03\x01\x04\x0d\x03\x0c\x0d\x01\x03\x01)\x02\x08\x01\x03\x01\x03\x01\x01\x05\x04\x07\x05\x16\x06\x01\x03\x01\x12\x03\x18\x01\x09\x01\x01\x02\x07\x08\x06\x01\x01\x01\x08\x12\x02\x0d:\x05\x07\x06\x013\x02\x01\x01\x01\x05\x01\x18\x01\x01\x01\x13\x01\x03\x02\x05\x01\x01\x06\x01\x0e\x04 \x01?\x08\x01$\x04\x13\x04\x10\x01$C7\x01\x01\x02\x05\x10@\x0a\x04\x02&\x01\x01\x05\x01\x02+\x01\xcd\x02\x01\x04\x02\x07\x01\x01\x01\x04\x02)\x01\x04\x02!\x01\x04\x02\x07\x01\x01\x01\x04\x02\x0f\x019\x01\x04\x02C%\x10\x10V\x02\x06\x03\xec\x04\x02\x11\x01\x1a\x05K\x03\x0b\x07\x14\x0b\x15\x0c\x14\x0c\x0d\x01\x03\x01\x02\x0c4\x02\x13\x0e\x01\x04\x01CY\x07+\x05F\x0a\x1f\x01\x0c\x04\x09\x17\x1e\x02\x05\x0b,\x04\x1a6\x1c\x04?\x02\x142\x01\x17\x02\x0b\x0314\x01\x0f\x01\x083*\x02\x04\x0a,\x01\x0b\x0e7\x16\x03\x0a$\x02\x0b\x05+\x02\x03)\x04\x01\x06\x01\x02\x03\x01\x05\xc0\x01\x13\x22\x0b\x96\x02\x02\x06\x02&\x02\x06\x02\x08\x01\x01\x01\x01\x01\x01\x01\x1f\x025\x01\x07\x01\x01\x03\x03\x01\x07\x03\x04\x02\x06\x04\x0d\x05\x03\x01\x07t\x01\x0d\x01\x10\x0de\x01\x04\x01\x02\x0a\x01\x01\x03\x05\x06\x01\x01\x01\x01\x01\x01\x04\x01\x0b\x02\x04\x05\x05\x04\x01\x11)\xad\x064\x96\x0e\xe5\x01\x06\x04\x03\x02\x0c&\x01\x01\x05\x01\x028\x07\x01\x10\x17\x09\x07\x01\x07\x01\x07\x01\x07\x01\x07\x01\x07\x01\x07\x01\x07\x01 /\x01\xd5\x03\x03\x19\x09\x07\x05\x02\x05\x04V\x06\x03\x01Z\x01\x04\x05+\x01^\x11 0\x10\x80\x04\xc03@\x8d\xad\x01C.\x02\x8d\x02\x03\x10\x0a\x02\x14/\x05\x08\x03q'\x09\x02g\x02R\x14\x15\x01!\x184\x0cD\x01\x01,\x06\x03\x01\x01\x03\x0a!\x05#\x0d\x1d\x033\x01\x0c\x0f\x01\x10\x10\x0a\x05\x017\x09\x0e\x12\x17\x03E\x01\x01\x01\x01\x18\x03\x02\x10\x02\x04\x0b\x06\x02\x06\x02\x06\x09\x07\x01\x07\x01+\x01\x0e\x06{\x15\xa4W\x0c\x17\x041\x84B\xee\x02\x02j&\x07\x0c\x05\x05\x0c\x01\x0d\x01\x05\x01\x01\x01\x02\x01\x02\x01l!\xeb\x02\x12@\x026(\x0ct\x05\x01\x87\x01$\x1a\x06\x1a\x0bY\x03\x06\x02\x06\x02\x06\x02\x03#\x0c\x01\x1a\x01\x13\x01\x02\x01\x0f\x02\x0e\x22{E5\x8b\x02\x1d\x031/ \x0d\x1e\x05+\x05\x1e\x02$\x04\x08\x01\x05*\x9e\x01\x12$\x04$\x04(\x084\x0c\x0b\x01\x0f\x01\x07\x01\x02\x01\x0b\x01\x0f\x01\x07\x01\x02\x034\x0c\xb7\x02\x09\x16\x0a\x08\x18\x06\x01*\x01\x09E\x06\x02\x01\x01,\x01\x02\x03\x01\x02\x17\x0a\x17\x09\x1fA\x13\x01\x02\x0a\x16\x0a\x1a\x06\x1a&8\x06\x02@\x04\x01\x02\x05\x08\x01\x03\x01\x1d*\x1d\x03\x1d#\x08\x01\x1c\x1b6\x0a\x16\x0a\x13\x0d\x12nI73\x0d3\x0d(\x22\x1c\x03\x01\x05\x17\xfa\x01*\x01\x02\x03\x02\x10\x062\x03\x03\x1d\x0a\x01\x08\x16*\x12.\x15\x1b\x17\x09F+\x05\x0a9\x09\x01\x0d\x19\x173\x11\x04\x08#\x03\x01\x09@\x01\x04\x09\x02\x0a\x01\x01\x01#\x12\x01\x22\x02\x01\x06\x04>\x07\x01\x01\x01\x04\x01\x0f\x01\x0a\x079\x17\x04\x01\x08\x02\x02\x02\x16\x01\x07\x01\x02\x01\x05\x03\x08\x02\x02\x02\x02\x03\x01\x06\x01\x05\x07\x1c\x0a\x01\x01\x02\x01\x01&\x01\x0a\x01\x01\x02\x01\x01\x04\x01\x02\x03\x01\x01\x01,B\x01\x03\x01\x04\x14\x03\x1eB\x02\x02\x01\x01\xb8\x016\x02\x07\x19\x06\x22?\x01\x01\x03\x01;6\x02\x01G\x1b\x02\x0e\x15\x07\xb9\x019g@\x1f\x08\x02\x01\x02\x08\x01\x02\x01\x1e\x01\x02\x02\x02\x02\x04]\x08\x02.\x02\x06\x01\x01\x01\x02\x1b3\x02\x0a\x11H\x05\x01\x12Ig\x08X!\x1f\x09\x01-\x01\x07\x01\x011\x1e\x02\x16\x01\x0eI\x07\x01\x02\x01,\x03\x01\x01\x02\x01\x03\x01\x01\x02\x02\x18\x06\x01\x02\x01%\x01\x02\x01\x04\x01\x01\x17,\x84\x02\x17\x09\x11\x01)\x03\x03o\x01O\x9a\x07fo\x11\xc4\x01\xcc\x14a\x0f\xb0\x08\x11\x06\x19\x9b\x1f\x05\xc7\x04\xb95/\xd1\x0d\xb9\x04\x07\x1f\x11O\x11\x1e\x120\x10\x04\x1f\x15\x05\x13\xb0\x03-\xd3\x01@ \x19\x02\x19,K\x049\x07\x11@\x02\x01\x01\x0c\x07\x09\xd69) as\xfdC\x04\x01\x07\x01\x02\x01\xa3\x02\x0f\x01\x1d\x03\x02\x01\x0e\x04\x08\x8c\x03\x84\x12k\x05\x0d\x03\x09\x07\x0a\x04\x01\xe1.U\x01G\x01\x02\x02\x01\x02\x02\x02\x04\x01\x0c\x01\x01\x01\x07\x01A\x01\x04\x02\x08\x01\x07\x01\x1c\x01\x04\x01\x05\x01\x01\x03\x07\x01\xd4\x02\x02\x19\x01\x19\x01\x1f\x01\x19\x01\x1f\x01\x19\x01\x1f\x01\x19\x01\x1f\x01\x19\x01\x08\xb4\x0e\x1f\x06\x06\xd5\x01\x07\x01\x11\x02\x07\x01\x02\x01\x05\x05>!\x01p-\x0a\x07\x10\x01\xc1\x02\x1e\x12,\xe4\x03\x1c\xe4\x01\x1e\x02\x01\xcf\x01\x1f\x01\x16\x08\x02\xe0\x01\x07\x01\x04\x01\x02\x01\x0f\x01\xc5\x01;D\x03\x01\x03\x01\xb4\x09\x04\x01\x1b\x01\x02\x01\x01\x02\x01\x01\x0a\x01\x04\x01\x01\x01\x01\x06\x01\x04\x01\x01\x01\x01\x01\x01\x03\x01\x02\x01\x01\x02\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x02\x01\x01\x02\x04\x01\x07\x01\x04\x01\x04\x01\x01\x01\x0a\x01\x11\x05\x03\x01\x05\x01\x11\xf4\x04\x1a\x06\x1a\x06\x1a\xf6\x1c\xe0\xcd\x02 \x9e\x22\x02\x8e-\x02\xb1:\x0f\xee\x04\xa2\x13\x9e\x04\xe2\x0b\xcb&\x05\xaaB\x86\x977"
}

fn numeric_runs() -> &'static [u8] {
    b"2\x02\x05\x01\x02\x03\xa1\x0b\x0a\x86\x01\x0a\xc6\x01\x0a\x9c\x03\x0av\x0a\x04\x06l\x0av\x0av\x0a\x02\x06n\x0ds\x0a\x08\x07g\x0ah\x07\x07\x13m\x0a`\x0av\x0aF\x14\x8c\x02\x0aF\x0a\xcf\x05\x14\xf1\x06\x03\xef\x01\x0a\x06\x0a\x16\x0a\xac\x02\x0a\x80\x01\x0b\xa5\x01\x0a\x06\x0a\xb6\x01\x0aV\x0a\x86\x01\x0a\x06\x0a\x96\x08\x01\x03\x06\x06\x0a\xc6\x013\x02\x05\xd6\x05<N\x16\xf6\x04\x1e\xe9\x0a\x01\x89\x06\x01\x19\x09\x0e\x03\xd7\x02\x04\x8a\x01\x0a\x1e\x08\x01\x0f \x0a'\x0f\xe0\xe6\x01\x0a\xbc\x01\x0a\xc0\x02\x06\x9a\x01\x0a&\x0a\xc6\x01\x0a\x16\x0aV\x0a\x96\x03\x0a\x96\xa6\x01\x0a\xed\x03-\x0c9\x11\x02\xd5\x02\x1b$\x04\x1d\x01\x08\x01\x86\x01\x05\xca\x01\x0a\xae\x07\x08\x19\x07'\x09K\x05\x16\x06\xa0\x01\x02\x02\x10\x02.@\x094\x02\x1e\x03K\x05h\x08\x18\x08)\x07\xca\x02\x060\x0a\x06\x0a\x96\x02\x1f\x9e\x01\x0a*\x04p\x07\x86\x01\x1e\x80\x01\x0a<\x0a\x90\x01\x0a\x07\x14\xfb\x01\x0a\xd6\x02\x0av\x0a\xf6\x02\x0af\x0a\x06\x14L\x0c\xa4\x03\x13]\x0a\x96\x05\x0aV\x1d\xe3\x01\x0aF\x0a6\x0a\xe6\x02\x0af\x15\xab\x08o\xc1y\x0a\xa6\x12\x0aV\x0a\x86\x01\x0a\x01\x07\x8e\x04\x0a\x86\x02\x17\xdd\x02\x03\xf9\xb9\x01\x0a\xc6\x0b\x14\x0c\x14l\x19\xd5\x082\xc0\x12\x0a\xa6\x03\x0a\xf6\x03\x0a\xf7\x01\x0a\xcc\x05\x09\x80\x01\x0a\x97\x06;\x01\x03\x01\x04L-\x01\x0f\xc2\x07\x0d\xe3\x15\x0a\x86\x88<"
}

fn uppercase_runs() -> &'static [u8] {
    b"@\x17\x01\x07!\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x02\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x02\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x02\x01\x01\x01\x01\x03\x02\x01\x01\x01\x02\x01\x03\x02\x04\x01\x02\x01\x03\x03\x02\x01\x02\x01\x01\x01\x01\x01\x02\x01\x01\x02\x01\x01\x02\x01\x03\x01\x01\x01\x02\x03\x01\x07\x01\x02\x01\x02\x01\x02\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x02\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x02\x01\x02\x01\x01\x03\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x07\x02\x01\x02\x02\x01\x01\x04\x01\x01\x01\x01\x01\x01\x01\x01\xa1\x02\x01\x01\x01\x03\x01\x08\x01\x06\x01\x01\x03\x01\x01\x01\x02\x01\x11\x01\x09#\x01\x02\x03\x03\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x05\x01\x02\x01\x01\x02\x0230\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x09\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x02\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x02\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x02&\xc9\x16&\x01\x01\x05\x01\xd2\x05V\x93\x11\x01\x06+\x02\x03\xc0\x02\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x09\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x09\x08\x08\x06\x0a\x08\x08\x08\x08\x06\x0b\x01\x01\x01\x01\x01\x01\x01\x08\x08H\x04\x0c\x04\x0c\x04\x0c\x05\x0b\x04\x86\x02\x01\x04\x01\x03\x03\x02\x03\x02\x01\x03\x05\x06\x01\x01\x01\x01\x01\x01\x04\x02\x04\x0a\x02\x05\x01\x1a\x10\x13\x01\xb2\x06\x1a\xb0\x0e00\x01\x01\x03\x02\x01\x01\x01\x01\x01\x01\x04\x01\x01\x02\x01\x08\x03\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x08\x01\x01\x01\x04\x01\xcd\xf2\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x13\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x87\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x03\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x0a\x01\x01\x01\x01\x02\x01\x01\x01\x01\x01\x01\x01\x01\x04\x01\x01\x01\x02\x01\x01\x01\x03\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x05\x01\x05\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x04\x01\x01\x01\x02\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x18\x01\xab\xae\x01\x1a\xc5\x09(\x88\x01$\x9c\x01\x0b\x01\x0f\x01\x07\x01\x02\xea\x0d3\x9d\x01\x16\xba\x16 \x80\xab\x01 @\x19\xc7\xca\x01\x1a\x1a\x1a\x1a\x1a\x1a\x01\x01\x02\x02\x01\x02\x02\x02\x04\x01\x08\x1a\x1a\x1a\x02\x01\x04\x02\x08\x01\x07\x1b\x02\x01\x04\x01\x05\x01\x01\x03\x07\x1b\x1a\x1a\x1a\x1a\x1a\x1a\x1a\x1a\x1a\x1a\x1a\x1e\x19!\x19!\x19!\x19!\x19!\x01\xb5\x22\x22\x8e\x10\x1a\x06\x1a\x06\x1a\xf6\x9c<"
}

fn lowercase_runs() -> &'static [u8] {
    b"*\x01\x0a\x01\x04\x01$\x18\x01\x08\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x02\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x02\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x02\x01\x01\x01\x01\x03\x02\x01\x01\x01\x02\x01\x03\x02\x04\x01\x02\x01\x03\x03\x02\x01\x02\x01\x01\x01\x01\x01\x02\x01\x01\x02\x01\x01\x02\x01\x03\x01\x01\x01\x02\x02\x02\x03\x06\x01\x02\x01\x02\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x02\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x02\x02\x01\x01\x01\x03\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x07\x02\x01\x02\x02\x01\x01\x04\x01\x01\x01\x01\x01\x01\x01\x01E\x02#\x07\x02\x1e\x05`\x01+\x01\x01\x01\x03\x01\x02\x04\x12\x01\x1b#\x01\x02\x03\x03\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x05\x01\x01\x02\x01\x02\x0230\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x09\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x02\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x02\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x010)\xc7\x16+\x01\x04\xf8\x05\x06\x82\x11\x09\x01\x01u\xc0\x01A\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x09\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x09\x08\x06\x0a\x08\x08\x08\x08\x06\x0a\x08\x08\x08\x08\x0e\x02\x08\x08\x08\x08\x08\x08\x05\x01\x02\x06\x01\x03\x03\x01\x02\x08\x04\x02\x02\x08\x08\x0a\x03\x01\x02y\x01\x0d\x01\x10\x0dm\x01\x03\x02\x03\x01\x1b\x01\x04\x01\x04\x01\x02\x02\x08\x04\x04\x01!\x10\x04\x01\xcb\x06\x1a\xc6\x0e0\x01\x01\x03\x02\x01\x01\x01\x01\x01\x01\x04\x01\x01\x02\x01\x08\x03\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x02\x07\x01\x01\x01\x04\x01\x0c&\x01\x01\x05\x01\x93\xf2\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x13\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x03\x85\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x03\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x0a\x01\x01\x01\x01\x02\x01\x01\x01\x01\x01\x01\x01\x01\x01\x04\x01\x01\x01\x02\x01\x01\x03\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x05\x01\x05\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x04\x01\x01\x01\x02\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x15\x04\x01\x01\x01\x03\xb5\x06+\x01\x0e\x06P\xc0\x9e\x01\x07\x0c\x05\xa9\x08\x1a\xcd\x09(\x88\x01$\x9b\x01\x0b\x01\x0f\x01\x07\x01\x02\xc3\x03\x01\x02\x03\x01*\x01\x09\x85\x0a3}\x16\xba\x16 \x80\xab\x01 ;\x19\xc6\xca\x01\x1a\x1a\x07\x01\x12\x1a\x1a\x1a\x04\x01\x01\x01\x07\x01\x0b\x1a\x1a\x1a\x1a\x1a\x1a\x1a\x1a\x1a\x1a\x1a\x1a\x1a\x1a\x1a\x1a\x1a\x1c\x1c\x19\x01\x06\x1a\x19\x01\x06\x1a\x19\x01\x06\x1a\x19\x01\x06\x1a\x19\x01\x06\x01\x01\xb4\x0e\x0a\x01\x14\x06\x06\x85\x02>\xb4\x11\x22\xbc\xad<"
}

// ---- G70: AsRef and AsMut (core's for str) ----

impl super::convert::AsRef<str> for str {
    fn as_ref(&self) -> &str {
        self
    }
}

impl super::convert::AsRef<[u8]> for str {
    fn as_ref(&self) -> &[u8] {
        self.as_bytes()
    }
}

impl super::convert::AsMut<str> for str {
    fn as_mut(&mut self) -> &mut str {
        self
    }
}
