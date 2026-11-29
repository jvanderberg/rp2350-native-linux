//! `String`: a `Vec<u8>` of UTF-8, so its layout is `{ptr, cap, len}`.

use super::intrinsics::{char_from_u32_unchecked, str_from_utf8_unchecked};
use super::option::Option::{self, None, Some};
use super::str::{decode_before, is_char_boundary};
use super::vec::Vec;
use super::clone::Clone;
use super::cmp::{Eq, PartialEq};
use super::ops::Deref;
use super::default::Default;
use super::convert::From;

pub struct String {
    vec: Vec<u8>,
}

impl String {
    pub fn new() -> String {
        String { vec: Vec::new() }
    }

    pub fn with_capacity(capacity: usize) -> String {
        String { vec: Vec::with_capacity(capacity) }
    }

    /// `String::from(&str)` (From<&str>, until rsc has From).
    pub fn from(s: &str) -> String {
        let mut vec = Vec::with_capacity(s.len());
        vec.extend_from_slice(s.as_bytes());
        String { vec }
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

    pub fn as_bytes(&self) -> &[u8] {
        self.vec.as_slice()
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.vec
    }

    pub unsafe fn as_mut_vec(&mut self) -> &mut Vec<u8> {
        &mut self.vec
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
        self.vec.extend_from_slice(&b[..n]);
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

impl Default for String {
    fn default() -> String {
        String::new()
    }
}

impl<'a> From<&'a str> for String {
    fn from(s: &'a str) -> String {
        String::from(s)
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
