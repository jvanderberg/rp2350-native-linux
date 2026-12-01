//! `std::ffi` (G110): `OsString`, the environment's values as they come
//! (on unix, any bytes). No `OsStr`: rsc has no custom DSTs (as with
//! Path), so OsStr's borrowed methods are OsString's own, by `&self`.

use super::clone::Clone;
use super::cmp::{Eq, PartialEq};
use super::convert::From;
use super::fmt;
use super::intrinsics::str_from_utf8_unchecked;
use super::option::Option::{self, None, Some};
use super::result::Result::{self, Err, Ok};
use super::str::is_utf8;
use super::string::String;
use super::vec::Vec;

pub struct OsString {
    inner: Vec<u8>,
}

impl OsString {
    pub fn new() -> OsString {
        OsString { inner: Vec::new() }
    }

    /// The bytes as a String, or self back when they aren't UTF-8.
    pub fn into_string(self) -> Result<String, OsString> {
        match String::from_utf8(self.inner) {
            Ok(s) => Ok(s),
            Err(e) => Err(OsString { inner: e.into_bytes() }),
        }
    }

    pub fn to_str(&self) -> Option<&str> {
        if is_utf8(self.inner.as_slice()) { Some(unsafe { str_from_utf8_unchecked(self.inner.as_slice()) }) } else { None }
    }

    /// Each invalid sequence as U+FFFD (a String where rustc's is a
    /// `Cow<str>`: std-lite has no Cow).
    pub fn to_string_lossy(&self) -> String {
        String::from_utf8_lossy(self.inner.as_slice())
    }

    /// rustc's takes any `AsRef<OsStr>`; here a str.
    pub fn push(&mut self, s: &str) {
        self.inner.extend_from_slice(s.as_bytes())
    }

    pub fn len(&self) -> usize {
        self.inner.len()
    }

    pub fn is_empty(&self) -> bool {
        self.inner.len() == 0
    }

    pub fn as_encoded_bytes(&self) -> &[u8] {
        self.inner.as_slice()
    }

    pub fn into_encoded_bytes(self) -> Vec<u8> {
        self.inner
    }

    #[doc(hidden)]
    pub fn __from_vec(inner: Vec<u8>) -> OsString {
        OsString { inner }
    }

    #[doc(hidden)]
    pub fn __bytes(&self) -> &[u8] {
        self.inner.as_slice()
    }

    #[doc(hidden)]
    pub fn __from_bytes(b: &[u8]) -> OsString {
        let mut inner = Vec::with_capacity(b.len());
        inner.extend_from_slice(b);
        OsString { inner }
    }
}

impl Clone for OsString {
    fn clone(&self) -> OsString {
        OsString { inner: self.inner.clone() }
    }
}

impl PartialEq for OsString {
    fn eq(&self, other: &OsString) -> bool {
        self.inner.as_slice() == other.inner.as_slice()
    }
}

impl Eq for OsString {}

impl PartialEq<str> for OsString {
    fn eq(&self, other: &str) -> bool {
        self.inner.as_slice() == other.as_bytes()
    }
}

impl<'a> PartialEq<&'a str> for OsString {
    fn eq(&self, other: &&'a str) -> bool {
        self.inner.as_slice() == other.as_bytes()
    }
}

impl From<String> for OsString {
    fn from(s: String) -> OsString {
        OsString { inner: s.into_bytes() }
    }
}

impl<'a> From<&'a str> for OsString {
    fn from(s: &'a str) -> OsString {
        OsString::__from_bytes(s.as_bytes())
    }
}

/// std's unix OsStr Debug: quoted, each valid char escaped as char's
/// Debug does but for the quotes (`"` escaped, `'` not), each invalid
/// byte as `\xNN`.
impl fmt::Debug for OsString {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("\"")?;
        let mut rest = self.inner.as_slice();
        loop {
            let (ok, bad) = match super::str::utf8_error(rest) {
                None => (rest.len(), 0),
                Some(e) => match e.error_len() {
                    Some(n) => (e.valid_up_to(), n),
                    None => (e.valid_up_to(), rest.len() - e.valid_up_to()),
                },
            };
            let valid = unsafe { str_from_utf8_unchecked(&rest[..ok]) };
            for c in valid.chars() {
                if c == '"' {
                    f.write_str("\\\"")?;
                } else if c == '\'' {
                    f.write_str("'")?;
                } else {
                    // char's Debug is `'` + escape_debug + `'`
                    let d = format!("{:?}", c);
                    f.write_str(&d[1..d.len() - 1])?;
                }
            }
            for b in rest[ok..ok + bad].iter() {
                write!(f, "\\x{:02X}", b)?;
            }
            if ok + bad == rest.len() {
                break;
            }
            rest = &rest[ok + bad..];
        }
        f.write_str("\"")
    }
}
