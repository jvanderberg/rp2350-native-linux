//! `String`: a `Vec<u8>` of UTF-8, so its layout is `{ptr, cap, len}`.

use super::intrinsics::{char_from_u32_unchecked, str_from_utf8_unchecked};
use super::option::Option::{self, None, Some};
use super::result::Result;
use super::str::{decode_at, decode_before, is_char_boundary, utf8_error, Utf8Error};
use super::vec::Vec;
use super::clone::Clone;
use super::cmp::{Eq, PartialEq};
use super::ops::{Add, AddAssign, Deref, DerefMut};
use super::default::Default;
use super::convert::From;
use super::fmt::Display;
use super::iter::{Extend, FromIterator, IntoIterator, Iterator};

pub struct String {
    vec: Vec<u8>,
}

/// `String::from_utf8`'s error: the bytes, and why they aren't UTF-8.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FromUtf8Error {
    bytes: Vec<u8>,
    error: Utf8Error,
}

impl FromUtf8Error {
    pub fn as_bytes(&self) -> &[u8] {
        self.bytes.as_slice()
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.bytes
    }

    pub fn utf8_error(&self) -> Utf8Error {
        self.error
    }
}

impl super::fmt::Display for FromUtf8Error {
    fn fmt(&self, f: &mut super::fmt::Formatter<'_>) -> super::fmt::Result {
        super::fmt::Display::fmt(&self.error, f)
    }
}

/// `c` as UTF-8 into `b`: its length.
pub(crate) fn encode_utf8(c: u32, b: &mut [u8; 4]) -> usize {
    if c < 0x80 {
        b[0] = c as u8;
        return 1;
    }
    let n = if c < 0x800 {
        b[0] = 0xC0 | (c >> 6) as u8;
        2
    } else if c < 0x10000 {
        b[0] = 0xE0 | (c >> 12) as u8;
        b[1] = 0x80 | ((c >> 6) & 0x3F) as u8;
        3
    } else {
        b[0] = 0xF0 | (c >> 18) as u8;
        b[1] = 0x80 | ((c >> 12) & 0x3F) as u8;
        b[2] = 0x80 | ((c >> 6) & 0x3F) as u8;
        4
    };
    b[n - 1] = 0x80 | (c & 0x3F) as u8;
    n
}

impl String {
    pub fn new() -> String {
        String { vec: Vec::new() }
    }

    pub fn with_capacity(capacity: usize) -> String {
        String { vec: Vec::with_capacity(capacity) }
    }


    pub fn len(&self) -> usize {
        self.vec.len()
    }

    pub fn is_empty(&self) -> bool {
        self.vec.len() == 0
    }

    pub fn capacity(&self) -> usize {
        self.vec.capacity()
    }

    pub fn reserve(&mut self, additional: usize) {
        self.vec.reserve(additional)
    }

    pub fn clear(&mut self) {
        self.vec.clear()
    }

    /// Deref to `str`.
    pub fn as_str(&self) -> &str {
        unsafe { str_from_utf8_unchecked(self.vec.as_slice()) }
    }

    /// DerefMut to `str` (G39's `as_deref_mut`): the bytes as a `&mut
    /// str`, by a pointer cast (no intrinsic: the bytes stay UTF-8, as
    /// `str`'s safe methods keep them).
    pub fn as_mut_str(&mut self) -> &mut str {
        let b = self.vec.as_mut_slice();
        unsafe { &mut *(b as *mut [u8] as *mut str) }
    }

    pub fn as_bytes(&self) -> &[u8] {
        self.vec.as_slice()
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.vec
    }

    pub unsafe fn as_mut_vec(&mut self) -> &mut Vec<u8> {
        &mut self.vec
    }

    /// alloc's: each char in order, the kept ones moved down over the
    /// dropped.
    pub fn retain<F: FnMut(char) -> bool>(&mut self, mut f: F) {
        let len = self.vec.len();
        let (mut i, mut del) = (0, 0);
        while i < len {
            let (c, n) = decode_at(self.vec.as_slice(), i);
            if !f(unsafe { char_from_u32_unchecked(c) }) {
                del += n;
            } else if del > 0 {
                let v = self.vec.as_mut_slice();
                for k in 0..n {
                    v[i - del + k] = v[i + k];
                }
            }
            i += n;
        }
        self.vec.truncate(len - del);
    }

    pub fn from_utf8(vec: Vec<u8>) -> Result<String, FromUtf8Error> {
        match utf8_error(vec.as_slice()) {
            None => Result::Ok(String { vec }),
            Some(error) => Result::Err(FromUtf8Error { bytes: vec, error }),
        }
    }

    /// alloc's (G253: a `Cow<str>`): borrowed when `v` is UTF-8; else
    /// owned, each maximal invalid subpart U+FFFD, the capacity starting
    /// at `v.len()` (alloc's).
    pub fn from_utf8_lossy(v: &[u8]) -> super::borrow::Cow<'_, str> {
        match utf8_error(v) {
            None => super::borrow::Cow::Borrowed(unsafe { str_from_utf8_unchecked(v) }),
            Some(_) => super::borrow::Cow::Owned(String::lossy_owned(v)),
        }
    }

    fn lossy_owned(v: &[u8]) -> String {
        let mut res = String::with_capacity(v.len());
        let mut rest = v;
        loop {
            match utf8_error(rest) {
                None => {
                    res.vec.extend_from_slice(rest);
                    return res;
                }
                Some(e) => {
                    let ok = e.valid_up_to();
                    res.vec.extend_from_slice(&rest[..ok]);
                    res.push_str("\u{FFFD}");
                    match e.error_len() {
                        Some(n) => rest = &rest[ok + n..],
                        None => return res,
                    }
                }
            }
        }
    }

    pub fn push_str(&mut self, s: &str) {
        self.vec.extend_from_slice(s.as_bytes())
    }

    pub fn push(&mut self, ch: char) {
        let c = ch as u32;
        if c < 0x80 {
            self.vec.push(c as u8);
            return;
        }
        let mut b = [0u8; 4];
        let n = encode_utf8(c, &mut b);
        self.vec.extend_from_slice(&b[..n]);
    }

    /// Inserts `ch` at byte `idx` (a char boundary, as rustc's assert).
    #[track_caller]
    pub fn insert(&mut self, idx: usize, ch: char) {
        if !is_char_boundary(self.as_str(), idx) {
            panic!("assertion failed: self.is_char_boundary(idx)");
        }
        let mut b = [0u8; 4];
        let n = encode_utf8(ch as u32, &mut b);
        self.insert_bytes(idx, &b[..n]);
    }

    /// Inserts `string` at byte `idx` (a char boundary, as rustc's assert).
    #[track_caller]
    pub fn insert_str(&mut self, idx: usize, string: &str) {
        if !is_char_boundary(self.as_str(), idx) {
            panic!("assertion failed: self.is_char_boundary(idx)");
        }
        self.insert_bytes(idx, string.as_bytes());
    }

    fn insert_bytes(&mut self, idx: usize, bytes: &[u8]) {
        let tail = self.vec.split_off(idx);
        self.vec.extend_from_slice(bytes);
        self.vec.extend_from_slice(tail.as_slice());
    }

    /// Removes and returns the char at byte `idx`: as rustc's, `self[idx..]`
    /// first (its out-of-bounds or char-boundary panic), then a char.
    #[track_caller]
    pub fn remove(&mut self, idx: usize) -> char {
        if self.as_str()[idx..].len() == 0 {
            panic!("cannot remove a char from the end of a string");
        }
        let (c, n) = decode_at(self.vec.as_slice(), idx);
        for _ in 0..n {
            self.vec.remove(idx);
        }
        unsafe { char_from_u32_unchecked(c) }
    }

    pub fn pop(&mut self) -> Option<char> {
        let len = self.vec.len();
        if len == 0 {
            return None;
        }
        let (c, n) = decode_before(self.vec.as_slice(), len);
        self.vec.truncate(len - n);
        Some(unsafe { char_from_u32_unchecked(c) })
    }

    #[track_caller]
    pub fn truncate(&mut self, new_len: usize) {
        if new_len <= self.len() {
            if !is_char_boundary(self.as_str(), new_len) {
                panic!("assertion failed: self.is_char_boundary(new_len)");
            }
            self.vec.truncate(new_len)
        }
    }
}

impl Deref for String {
    type Target = str;
    fn deref(&self) -> &str {
        self.as_str()
    }
}

impl DerefMut for String {
    fn deref_mut(&mut self) -> &mut str {
        self.as_mut_str()
    }
}

impl Default for String {
    fn default() -> String {
        String::new()
    }
}

/// alloc's: exactly `s.len()` of capacity. (Was an inherent
/// `String::from(&str)` until rsc had From: it shadowed the other From
/// impls, so `String::from(a_string)` and `String::from('c')` were E0308.)
impl<'a> From<&'a str> for String {
    fn from(s: &'a str) -> String {
        let mut vec = Vec::with_capacity(s.len());
        vec.extend_from_slice(s.as_bytes());
        String { vec }
    }
}

impl<'a> From<&'a String> for String {
    fn from(s: &'a String) -> String {
        String::from(s.as_str())
    }
}

impl<'a> From<&'a mut str> for String {
    fn from(s: &'a mut str) -> String {
        String::from(&*s)
    }
}

/// alloc's `c.to_string()`: exactly the char's UTF-8 length of capacity.
impl From<char> for String {
    fn from(c: char) -> String {
        let mut s = String::with_capacity(super::str::CharExt::len_utf8(c));
        s.push(c);
        s
    }
}

/// G162: alloc's (vec/mod.rs: `s.as_bytes().to_vec()`, exactly `s.len()`
/// of capacity).
impl<'a> From<&'a str> for Vec<u8> {
    fn from(s: &'a str) -> Vec<u8> {
        let mut v = Vec::with_capacity(s.len());
        v.extend_from_slice(s.as_bytes());
        v
    }
}

/// G162: alloc's, the String's buffer.
impl From<String> for Vec<u8> {
    fn from(s: String) -> Vec<u8> {
        s.into_bytes()
    }
}

impl Clone for String {
    fn clone(&self) -> String {
        String::from(self.as_str())
    }
}

impl PartialEq for String {
    fn eq(&self, other: &String) -> bool {
        self.as_str() == other.as_str()
    }
}

impl Eq for String {}

/// Byte-wise, as `str`'s (rustc's). In a module of its own: `Option` here
/// is the prelude's, the one PartialOrd names (core's in the host build).
mod ord {
    use super::super::cmp::{Ord, Ordering, PartialOrd};
    use super::String;

    impl PartialOrd for String {
        fn partial_cmp(&self, other: &String) -> Option<Ordering> {
            PartialOrd::partial_cmp(self.as_str(), other.as_str())
        }
    }

    impl Ord for String {
        fn cmp(&self, other: &String) -> Ordering {
            Ord::cmp(self.as_str(), other.as_str())
        }
    }
}

impl PartialEq<str> for String {
    fn eq(&self, other: &str) -> bool {
        self.as_str() == other
    }
}

impl<'a> PartialEq<&'a str> for String {
    fn eq(&self, other: &&'a str) -> bool {
        self.as_str() == *other
    }
}

impl PartialEq<String> for str {
    fn eq(&self, other: &String) -> bool {
        self == other.as_str()
    }
}

impl<'a> PartialEq<String> for &'a str {
    fn eq(&self, other: &String) -> bool {
        *self == other.as_str()
    }
}

/// `s + "x"`: appends, reusing `s`'s buffer (rustc's only String + impl;
/// `s + &t` reaches it through deref coercion).
impl<'a> Add<&'a str> for String {
    type Output = String;
    fn add(mut self, other: &'a str) -> String {
        self.push_str(other);
        self
    }
}

/// `s += "x"`.
impl<'a> AddAssign<&'a str> for String {
    fn add_assign(&mut self, other: &'a str) {
        self.push_str(other);
    }
}

/// Room for size_hint's lower bound (in bytes, as alloc's), then a push
/// of each char.
impl Extend<char> for String {
    fn extend<I: IntoIterator<Item = char>>(&mut self, iter: I) {
        let it = iter.into_iter();
        let (lower, _) = it.size_hint();
        self.reserve(lower);
        it.for_each(|c: char| self.push(c));
    }
    fn extend_reserve(&mut self, additional: usize) {
        self.reserve(additional);
    }
}

impl<'a> Extend<&'a char> for String {
    fn extend<I: IntoIterator<Item = &'a char>>(&mut self, iter: I) {
        let it = iter.into_iter();
        let (lower, _) = it.size_hint();
        self.reserve(lower);
        it.for_each(|c: &'a char| self.push(*c));
    }
    fn extend_reserve(&mut self, additional: usize) {
        self.reserve(additional);
    }
}

impl<'a> Extend<&'a str> for String {
    fn extend<I: IntoIterator<Item = &'a str>>(&mut self, iter: I) {
        iter.into_iter().for_each(|s: &'a str| self.push_str(s));
    }
}

impl Extend<String> for String {
    fn extend<I: IntoIterator<Item = String>>(&mut self, iter: I) {
        iter.into_iter().for_each(|s: String| self.push_str(s.as_str()));
    }
}

impl FromIterator<char> for String {
    fn from_iter<I: IntoIterator<Item = char>>(iter: I) -> String {
        let mut buf = String::new();
        buf.extend(iter);
        buf
    }
}

impl<'a> FromIterator<&'a char> for String {
    fn from_iter<I: IntoIterator<Item = &'a char>>(iter: I) -> String {
        let mut buf = String::new();
        buf.extend(iter);
        buf
    }
}

impl<'a> FromIterator<&'a str> for String {
    fn from_iter<I: IntoIterator<Item = &'a str>>(iter: I) -> String {
        let mut buf = String::new();
        buf.extend(iter);
        buf
    }
}

/// The first String's buffer, with the rest appended (alloc's).
impl FromIterator<String> for String {
    fn from_iter<I: IntoIterator<Item = String>>(iter: I) -> String {
        let mut it = iter.into_iter();
        match it.next() {
            None => String::new(),
            Some(mut buf) => {
                buf.extend(it);
                buf
            }
        }
    }
}

/// `x.to_string()` for every Display type: ints, floats, bool, char, str,
/// String, a user's (alloc's blanket impl; its str and String
/// specializations only copy, with the same result).
pub trait ToString {
    fn to_string(&self) -> String;
}

impl<T: Display + ?Sized> ToString for T {
    fn to_string(&self) -> String {
        format!("{}", self)
    }
}

// ---- G70: AsRef and AsMut (alloc's for String) ----

impl super::convert::AsRef<str> for String {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl super::convert::AsRef<[u8]> for String {
    fn as_ref(&self) -> &[u8] {
        self.as_bytes()
    }
}

impl super::convert::AsMut<str> for String {
    fn as_mut(&mut self) -> &mut str {
        self.as_mut_str()
    }
}
