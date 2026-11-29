//! `str` methods that need no closures or iterators, as a trait in the
//! prelude (rsc has `len`, `is_empty` and `as_bytes` built in).

use super::option::Option::{self, None, Some};
use super::result::Result;
use super::string::String;

/// A type parsed from a string (`str::parse`); the integers' are in
/// std::num.
pub trait FromStr: Sized {
    type Err;
    fn from_str(s: &str) -> Result<Self, Self::Err>;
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

pub fn find(s: &str, pat: &str) -> Option<usize> {
    let (s, p) = (s.as_bytes(), pat.as_bytes());
    if p.len() > s.len() {
        return None;
    }
    for i in 0..s.len() - p.len() + 1 {
        if matches_at(s, p, i) {
            return Some(i);
        }
    }
    None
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

/// The methods forward to the free functions above, which std-lite calls
/// directly (under rustc, str's inherent methods would shadow these).
pub trait StrExt {
    fn is_char_boundary(&self, index: usize) -> bool;
    fn starts_with(&self, pat: &str) -> bool;
    fn ends_with(&self, pat: &str) -> bool;
    fn find(&self, pat: &str) -> Option<usize>;
    fn contains(&self, pat: &str) -> bool;
    fn trim_start(&self) -> &str;
    fn trim_end(&self) -> &str;
    fn trim(&self) -> &str;
    fn eq_ignore_ascii_case(&self, other: &str) -> bool;
    fn to_ascii_uppercase(&self) -> String;
    fn to_ascii_lowercase(&self) -> String;
    fn repeat(&self, n: usize) -> String;
    fn to_owned(&self) -> String;
    /// (ToString, which rsc doesn't have, for `str`.)
    fn to_string(&self) -> String;
    fn parse<F: FromStr>(&self) -> Result<F, F::Err>;
}

impl StrExt for str {
    fn is_char_boundary(&self, index: usize) -> bool {
        is_char_boundary(self, index)
    }

    fn starts_with(&self, pat: &str) -> bool {
        let (s, p) = (self.as_bytes(), pat.as_bytes());
        p.len() <= s.len() && matches_at(s, p, 0)
    }

    fn ends_with(&self, pat: &str) -> bool {
        let (s, p) = (self.as_bytes(), pat.as_bytes());
        p.len() <= s.len() && matches_at(s, p, s.len() - p.len())
    }

    fn find(&self, pat: &str) -> Option<usize> {
        find(self, pat)
    }

    fn contains(&self, pat: &str) -> bool {
        find(self, pat).is_some()
    }

    fn trim_start(&self) -> &str {
        trim_start(self)
    }

    fn trim_end(&self) -> &str {
        trim_end(self)
    }

    fn trim(&self) -> &str {
        trim_end(trim_start(self))
    }

    fn eq_ignore_ascii_case(&self, other: &str) -> bool {
        eq_ignore_ascii_case(self, other)
    }

    fn to_ascii_uppercase(&self) -> String {
        ascii_case(self, true)
    }

    fn to_ascii_lowercase(&self) -> String {
        ascii_case(self, false)
    }

    fn repeat(&self, n: usize) -> String {
        repeat(self, n)
    }

    fn to_owned(&self) -> String {
        String::from(self)
    }

    fn to_string(&self) -> String {
        String::from(self)
    }

    fn parse<F: FromStr>(&self) -> Result<F, F::Err> {
        F::from_str(self)
    }
}
