//! `std::ffi` (G110): `OsString`, the environment's values as they come
//! (on unix, any bytes), and G171's `OsStr` (an unsized newtype, after
//! S's G234), which OsString derefs to, as std's.

use super::borrow::{Borrow, Cow, ToOwned};
use super::clone::Clone;
use super::cmp::{Eq, Ord, Ordering, PartialEq};
use super::convert::{AsRef, From};
use super::default::Default;
use super::hash::{Hash, Hasher};
use super::ops::Deref;
use super::fmt;
use super::intrinsics::str_from_utf8_unchecked;
use super::option::Option::{self, None, Some};
use super::result::Result::{self, Err, Ok};
use super::str::is_utf8;
use super::string::String;
use super::vec::Vec;

/// G171: std's borrowed OS string (an unsized newtype over the bytes,
/// after S's G234), `&OsStr` a (pointer, length) pair.
pub struct OsStr {
    inner: [u8],
}

impl OsStr {
    pub fn new<S: AsRef<OsStr> + ?Sized>(s: &S) -> &OsStr {
        s.as_ref()
    }

    /// std's; here any bytes are an OsStr (unix).
    pub unsafe fn from_encoded_bytes_unchecked(b: &[u8]) -> &OsStr {
        unsafe { &*(b as *const [u8] as *const OsStr) }
    }

    pub fn as_encoded_bytes(&self) -> &[u8] {
        &self.inner
    }

    pub fn to_str(&self) -> Option<&str> {
        if is_utf8(&self.inner) { Some(unsafe { str_from_utf8_unchecked(&self.inner) }) } else { None }
    }

    /// Each invalid sequence as U+FFFD; borrowed when it is UTF-8.
    pub fn to_string_lossy(&self) -> Cow<'_, str> {
        match self.to_str() {
            Some(s) => Cow::Borrowed(s),
            None => Cow::Owned(String::from_utf8_lossy(&self.inner)),
        }
    }

    pub fn to_os_string(&self) -> OsString {
        OsString::__from_bytes(&self.inner)
    }

    pub fn len(&self) -> usize {
        self.inner.len()
    }

    pub fn is_empty(&self) -> bool {
        self.inner.len() == 0
    }
}

pub struct OsString {
    inner: Vec<u8>,
}

impl OsString {
    pub fn new() -> OsString {
        OsString { inner: Vec::new() }
    }

    pub fn with_capacity(n: usize) -> OsString {
        OsString { inner: Vec::with_capacity(n) }
    }

    /// The bytes as a String, or self back when they aren't UTF-8.
    pub fn into_string(self) -> Result<String, OsString> {
        match String::from_utf8(self.inner) {
            Ok(s) => Ok(s),
            Err(e) => Err(OsString { inner: e.into_bytes() }),
        }
    }

    pub fn push<T: AsRef<OsStr>>(&mut self, s: T) {
        self.inner.extend_from_slice(&s.as_ref().inner)
    }

    pub fn as_os_str(&self) -> &OsStr {
        unsafe { OsStr::from_encoded_bytes_unchecked(self.inner.as_slice()) }
    }

    pub fn clear(&mut self) {
        self.inner.clear()
    }

    pub fn into_encoded_bytes(self) -> Vec<u8> {
        self.inner
    }

    pub(crate) fn truncate(&mut self, n: usize) {
        self.inner.truncate(n)
    }

    #[doc(hidden)]
    pub fn __from_vec(inner: Vec<u8>) -> OsString {
        OsString { inner }
    }

    #[doc(hidden)]
    pub fn __from_bytes(b: &[u8]) -> OsString {
        let mut inner = Vec::with_capacity(b.len());
        inner.extend_from_slice(b);
        OsString { inner }
    }
}

impl Deref for OsString {
    type Target = OsStr;
    fn deref(&self) -> &OsStr {
        self.as_os_str()
    }
}

impl Borrow<OsStr> for OsString {
    fn borrow(&self) -> &OsStr {
        self.as_os_str()
    }
}

impl ToOwned for OsStr {
    type Owned = OsString;
    fn to_owned(&self) -> OsString {
        self.to_os_string()
    }
}

impl AsRef<OsStr> for OsStr {
    fn as_ref(&self) -> &OsStr {
        self
    }
}

impl AsRef<OsStr> for OsString {
    fn as_ref(&self) -> &OsStr {
        self.as_os_str()
    }
}

impl AsRef<OsStr> for str {
    fn as_ref(&self) -> &OsStr {
        unsafe { OsStr::from_encoded_bytes_unchecked(self.as_bytes()) }
    }
}

impl AsRef<OsStr> for String {
    fn as_ref(&self) -> &OsStr {
        unsafe { OsStr::from_encoded_bytes_unchecked(self.as_bytes()) }
    }
}

impl Clone for OsString {
    fn clone(&self) -> OsString {
        OsString { inner: self.inner.clone() }
    }
}

impl Default for OsString {
    fn default() -> OsString {
        OsString::new()
    }
}

impl PartialEq for OsStr {
    fn eq(&self, other: &OsStr) -> bool {
        &self.inner == &other.inner
    }
}

impl Eq for OsStr {}

impl PartialEq<str> for OsStr {
    fn eq(&self, other: &str) -> bool {
        &self.inner == other.as_bytes()
    }
}

impl Ord for OsStr {
    fn cmp(&self, other: &OsStr) -> Ordering {
        Ord::cmp(&self.inner, &other.inner)
    }
}

impl Hash for OsStr {
    fn hash<H: Hasher>(&self, h: &mut H) {
        self.inner.hash(h)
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

impl Ord for OsString {
    fn cmp(&self, other: &OsString) -> Ordering {
        Ord::cmp(self.inner.as_slice(), other.inner.as_slice())
    }
}

impl Hash for OsString {
    fn hash<H: Hasher>(&self, h: &mut H) {
        self.inner.as_slice().hash(h)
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

impl fmt::Debug for OsString {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        fmt::Debug::fmt(self.as_os_str(), f)
    }
}

/// std's unix OsStr Debug: quoted, each valid char escaped as char's
/// Debug does but for the quotes (`"` escaped, `'` not), each invalid
/// byte as `\xNN`.
impl fmt::Debug for OsStr {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("\"")?;
        let mut rest = &self.inner;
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

/// PartialOrd by the bytes. In a module of its own, as borrow.rs's
/// cow_ord: `Option` here is the prelude's.
mod os_ord {
    use super::super::cmp::{Ord, Ordering, PartialOrd};
    use super::{OsStr, OsString};

    impl PartialOrd for OsStr {
        fn partial_cmp(&self, other: &OsStr) -> Option<Ordering> {
            Some(self.cmp(other))
        }
    }

    impl PartialOrd for OsString {
        fn partial_cmp(&self, other: &OsString) -> Option<Ordering> {
            Some(self.cmp(other))
        }
    }
}
