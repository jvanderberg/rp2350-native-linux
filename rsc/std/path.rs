//! `std::path` (G171, after S's G234's unsized newtypes): `Path` (over
//! an OsStr), `PathBuf` (over an OsString), `Component`, `Components` and
//! `Display`, as std's on unix (no prefixes; `/` the only separator):
//! std's Components state machine, so file_name, parent, extension,
//! file_stem, push, pop, join and comparisons treat repeated `/`, `.` and
//! a trailing `/` as std does.

use super::borrow::{Borrow, Cow, ToOwned};
use super::clone::Clone;
use super::cmp::{Eq, Ord, Ordering, PartialEq};
use super::convert::{AsRef, From};
use super::default::Default;
use super::ffi::{OsStr, OsString};
use super::fmt;
use super::hash::{Hash, Hasher};
use super::iter::{DoubleEndedIterator, FromIterator, IntoIterator, Iterator};
use super::ops::Deref;
use super::option::Option::{self, None, Some};
use super::string::String;

fn os(b: &[u8]) -> &OsStr {
    unsafe { OsStr::from_encoded_bytes_unchecked(b) }
}

/// One component of a path, as std's (without `Prefix`, which unix never
/// has); its order is std's derived one.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Component<'a> {
    RootDir,
    CurDir,
    ParentDir,
    Normal(&'a OsStr),
}

impl<'a> Component<'a> {
    pub fn as_os_str(self) -> &'a OsStr {
        match self {
            Component::RootDir => os(b"/"),
            Component::CurDir => os(b"."),
            Component::ParentDir => os(b".."),
            Component::Normal(p) => p,
        }
    }
}

impl<'a> Hash for Component<'a> {
    fn hash<H: Hasher>(&self, h: &mut H) {
        self.as_os_str().hash(h)
    }
}

impl<'a> AsRef<OsStr> for Component<'a> {
    fn as_ref(&self) -> &OsStr {
        self.as_os_str()
    }
}

// std's states: StartDir, Body, Done (no Prefix on unix)
const START: u8 = 1;
const BODY: u8 = 2;
const DONE: u8 = 3;

/// `Path::components`: std's double-ended state machine (`path` the part
/// not yet consumed from either end).
#[derive(Clone)]
pub struct Components<'a> {
    path: &'a [u8],
    has_root: bool,
    front: u8,
    back: u8,
}

/// The component of one separator-free piece: `.` and the empty one are
/// none (normalized away; a leading `.` is CurDir, by include_cur_dir).
fn parse_one(c: &[u8]) -> Option<Component<'_>> {
    match c {
        b"." | b"" => None,
        b".." => Some(Component::ParentDir),
        _ => Some(Component::Normal(os(c))),
    }
}

impl<'a> Components<'a> {
    fn finished(&self) -> bool {
        self.front == DONE || self.back == DONE || self.front > self.back
    }

    fn include_cur_dir(&self) -> bool {
        if self.has_root {
            return false;
        }
        let p = self.path;
        p == b"." || (p.len() > 1 && p[0] == b'.' && p[1] == b'/')
    }

    fn len_before_body(&self) -> usize {
        if self.front > START {
            return 0;
        }
        (self.has_root as usize) + (self.include_cur_dir() as usize)
    }

    fn parse_next(&self) -> (usize, Option<Component<'a>>) {
        let p = self.path;
        let mut i = 0;
        while i < p.len() && p[i] != b'/' {
            i += 1;
        }
        let extra = if i < p.len() { 1 } else { 0 };
        (i + extra, parse_one(&p[..i]))
    }

    fn parse_next_back(&self) -> (usize, Option<Component<'a>>) {
        let p = self.path;
        let start = self.len_before_body();
        let mut i = p.len();
        while i > start && p[i - 1] != b'/' {
            i -= 1;
        }
        let extra = if i > start { 1 } else { 0 };
        (p.len() - i + extra, parse_one(&p[i..]))
    }

    fn trim_left(&mut self) {
        while !self.path.is_empty() {
            let (n, c) = self.parse_next();
            if c.is_some() {
                return;
            }
            self.path = &self.path[n..];
        }
    }

    fn trim_right(&mut self) {
        while self.path.len() > self.len_before_body() {
            let (n, c) = self.parse_next_back();
            if c.is_some() {
                return;
            }
            self.path = &self.path[..self.path.len() - n];
        }
    }

    /// What is left, as a Path (separators trimmed at a body end).
    pub fn as_path(&self) -> &'a Path {
        let mut c = self.clone();
        if c.front == BODY {
            c.trim_left();
        }
        if c.back == BODY {
            c.trim_right();
        }
        Path::from_bytes(c.path)
    }
}

impl<'a> Iterator for Components<'a> {
    type Item = Component<'a>;
    fn next(&mut self) -> Option<Component<'a>> {
        while !self.finished() {
            if self.front == BODY {
                if self.path.is_empty() {
                    self.front = DONE;
                } else {
                    let (n, c) = self.parse_next();
                    self.path = &self.path[n..];
                    if c.is_some() {
                        return c;
                    }
                }
            } else {
                self.front = BODY;
                if self.has_root {
                    self.path = &self.path[1..];
                    return Some(Component::RootDir);
                } else if self.include_cur_dir() {
                    self.path = &self.path[1..];
                    return Some(Component::CurDir);
                }
            }
        }
        None
    }
}

impl<'a> DoubleEndedIterator for Components<'a> {
    fn next_back(&mut self) -> Option<Component<'a>> {
        while !self.finished() {
            if self.back == BODY {
                if self.path.len() > self.len_before_body() {
                    let (n, c) = self.parse_next_back();
                    self.path = &self.path[..self.path.len() - n];
                    if c.is_some() {
                        return c;
                    }
                } else {
                    self.back = START;
                }
            } else {
                self.back = DONE;
                if self.has_root {
                    self.path = &self.path[..self.path.len() - 1];
                    return Some(Component::RootDir);
                } else if self.include_cur_dir() {
                    self.path = &self.path[..self.path.len() - 1];
                    return Some(Component::CurDir);
                }
            }
        }
        None
    }
}

/// std's: `Components([RootDir, Normal("a")])`, the components left.
impl<'a> fmt::Debug for Components<'a> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Components").field(&CompList(self.clone())).finish()
    }
}

struct CompList<'a>(Components<'a>);

impl<'a> fmt::Debug for CompList<'a> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut l = f.debug_list();
        let mut c = self.0.clone();
        while let Some(x) = c.next() {
            l.entry(&x);
        }
        l.finish()
    }
}

/// A borrowed path: an OsStr, compared and hashed by its components.
pub struct Path {
    inner: OsStr,
}

impl Path {
    pub fn new<S: AsRef<OsStr> + ?Sized>(s: &S) -> &Path {
        unsafe { &*(s.as_ref() as *const OsStr as *const Path) }
    }

    fn from_bytes(b: &[u8]) -> &Path {
        Path::new(os(b))
    }

    fn bytes(&self) -> &[u8] {
        self.inner.as_encoded_bytes()
    }

    pub fn as_os_str(&self) -> &OsStr {
        &self.inner
    }

    pub fn to_str(&self) -> Option<&str> {
        self.inner.to_str()
    }

    pub fn to_string_lossy(&self) -> Cow<'_, str> {
        self.inner.to_string_lossy()
    }

    pub fn to_path_buf(&self) -> PathBuf {
        PathBuf { inner: self.inner.to_os_string() }
    }

    pub fn has_root(&self) -> bool {
        let b = self.bytes();
        !b.is_empty() && b[0] == b'/'
    }

    pub fn is_absolute(&self) -> bool {
        self.has_root()
    }

    pub fn is_relative(&self) -> bool {
        !self.has_root()
    }

    pub fn components(&self) -> Components<'_> {
        Components { path: self.bytes(), has_root: self.has_root(), front: START, back: BODY }
    }

    pub fn parent(&self) -> Option<&Path> {
        let mut c = self.components();
        match c.next_back() {
            Some(Component::RootDir) | None => None,
            Some(_) => Some(c.as_path()),
        }
    }

    pub fn file_name(&self) -> Option<&OsStr> {
        match self.components().next_back() {
            Some(Component::Normal(p)) => Some(p),
            _ => None,
        }
    }

    /// std's rsplit_file_at_dot: (before, after) the last `.`, a leading
    /// `.` (or `..`) being part of the stem.
    fn split_dot(&self) -> Option<(Option<&OsStr>, Option<&OsStr>)> {
        let f = match self.file_name() {
            Some(f) => f.as_encoded_bytes(),
            None => return None,
        };
        if f == b".." {
            return Some((Some(os(f)), None));
        }
        let mut i = f.len();
        while i > 0 && f[i - 1] != b'.' {
            i -= 1;
        }
        if i <= 1 {
            return Some((Some(os(f)), None));
        }
        Some((Some(os(&f[..i - 1])), Some(os(&f[i..]))))
    }

    pub fn file_stem(&self) -> Option<&OsStr> {
        match self.split_dot() {
            Some((b, _)) => b,
            None => None,
        }
    }

    pub fn extension(&self) -> Option<&OsStr> {
        match self.split_dot() {
            Some((_, a)) => a,
            None => None,
        }
    }

    pub fn starts_with<P: AsRef<Path>>(&self, base: P) -> bool {
        let mut a = self.components();
        let mut b = base.as_ref().components();
        loop {
            match b.next() {
                None => return true,
                Some(y) => match a.next() {
                    Some(x) if x == y => {}
                    _ => return false,
                },
            }
        }
    }

    pub fn ends_with<P: AsRef<Path>>(&self, child: P) -> bool {
        let mut a = self.components();
        let mut b = child.as_ref().components();
        loop {
            match b.next_back() {
                None => return true,
                Some(y) => match a.next_back() {
                    Some(x) if x == y => {}
                    _ => return false,
                },
            }
        }
    }

    pub fn join<P: AsRef<Path>>(&self, path: P) -> PathBuf {
        let mut buf = self.to_path_buf();
        buf.push(path);
        buf
    }

    pub fn with_file_name<S: AsRef<OsStr>>(&self, name: S) -> PathBuf {
        let mut buf = self.to_path_buf();
        buf.set_file_name(name);
        buf
    }

    pub fn with_extension<S: AsRef<OsStr>>(&self, ext: S) -> PathBuf {
        let mut buf = self.to_path_buf();
        buf.set_extension(ext);
        buf
    }

    pub fn display(&self) -> Display<'_> {
        Display { path: self }
    }
}

/// `Path::display`'s: the path lossily as UTF-8 (std's OsStr Display: a
/// valid one honours the width and fill).
pub struct Display<'a> {
    path: &'a Path,
}

impl<'a> fmt::Display for Display<'a> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.path.to_str() {
            Some(s) => fmt::Display::fmt(s, f),
            None => f.write_str(&*String::from_utf8_lossy(self.path.bytes())),
        }
    }
}

impl<'a> fmt::Debug for Display<'a> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.path, f)
    }
}

impl fmt::Debug for Path {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.inner, f)
    }
}

/// std's: equal when the components are (so `a//b/` == `a/b`).
impl PartialEq for Path {
    fn eq(&self, other: &Path) -> bool {
        if self.bytes() == other.bytes() {
            return true;
        }
        let mut a = self.components();
        let mut b = other.components();
        loop {
            match (a.next(), b.next()) {
                (None, None) => return true,
                (Some(x), Some(y)) if x == y => {}
                _ => return false,
            }
        }
    }
}

impl Eq for Path {}

/// std's: by components.
impl Ord for Path {
    fn cmp(&self, other: &Path) -> Ordering {
        let mut a = self.components();
        let mut b = other.components();
        loop {
            match (a.next(), b.next()) {
                (None, None) => return Ordering::Equal,
                (None, _) => return Ordering::Less,
                (_, None) => return Ordering::Greater,
                (Some(x), Some(y)) => {
                    let o = x.cmp(&y);
                    if o != Ordering::Equal {
                        return o;
                    }
                }
            }
        }
    }
}

/// By components, as Eq (std's hashes the bytes with separators and `.`
/// normalized; a HashMap's order isn't std's anyway).
impl Hash for Path {
    fn hash<H: Hasher>(&self, h: &mut H) {
        let mut c = self.components();
        while let Some(x) = c.next() {
            x.as_os_str().hash(h);
        }
    }
}

impl ToOwned for Path {
    type Owned = PathBuf;
    fn to_owned(&self) -> PathBuf {
        self.to_path_buf()
    }
}

impl AsRef<Path> for Path {
    fn as_ref(&self) -> &Path {
        self
    }
}

impl AsRef<OsStr> for Path {
    fn as_ref(&self) -> &OsStr {
        &self.inner
    }
}

impl AsRef<Path> for OsStr {
    fn as_ref(&self) -> &Path {
        Path::new(self)
    }
}

impl AsRef<Path> for OsString {
    fn as_ref(&self) -> &Path {
        Path::new(self.as_os_str())
    }
}

impl AsRef<Path> for str {
    fn as_ref(&self) -> &Path {
        Path::from_bytes(self.as_bytes())
    }
}

impl AsRef<Path> for String {
    fn as_ref(&self) -> &Path {
        Path::from_bytes(self.as_bytes())
    }
}

impl<'a> AsRef<Path> for Cow<'a, OsStr> {
    fn as_ref(&self) -> &Path {
        Path::new(&**self)
    }
}

/// An owned path: an OsString, with std's push, pop and set_ methods.
pub struct PathBuf {
    inner: OsString,
}

impl PathBuf {
    pub fn new() -> PathBuf {
        PathBuf { inner: OsString::new() }
    }

    pub fn with_capacity(n: usize) -> PathBuf {
        PathBuf { inner: OsString::with_capacity(n) }
    }

    pub fn as_path(&self) -> &Path {
        Path::new(self.inner.as_os_str())
    }

    pub fn into_os_string(self) -> OsString {
        self.inner
    }

    /// std's (unix): an absolute path replaces this one; otherwise a `/`
    /// unless this ends in one (or is empty), then the path.
    pub fn push<P: AsRef<Path>>(&mut self, path: P) {
        let p = path.as_ref();
        if p.is_absolute() {
            self.inner.clear();
        } else {
            let b = self.inner.as_encoded_bytes();
            if !b.is_empty() && b[b.len() - 1] != b'/' {
                self.inner.push("/");
            }
        }
        self.inner.push(p.as_os_str());
    }

    /// Truncates to the parent; false when there is none.
    pub fn pop(&mut self) -> bool {
        let n = match self.as_path().parent() {
            Some(p) => p.bytes().len(),
            None => return false,
        };
        self.inner.truncate(n);
        true
    }

    pub fn set_file_name<S: AsRef<OsStr>>(&mut self, name: S) {
        if self.as_path().file_name().is_some() {
            self.pop();
        }
        self.push(Path::new(name.as_ref()));
    }

    /// std's: false (nothing changed) without a file name; else the old
    /// extension (if any) replaced by `ext` (none when it is empty).
    pub fn set_extension<S: AsRef<OsStr>>(&mut self, ext: S) -> bool {
        let e = ext.as_ref().as_encoded_bytes();
        let mut i = 0;
        while i < e.len() {
            if e[i] == b'/' {
                panic!("extension cannot contain path separators: {:?}", ext.as_ref());
            }
            i += 1;
        }
        let end = match self.as_path().file_stem() {
            Some(s) => {
                let b = s.as_encoded_bytes();
                b.as_ptr() as usize + b.len() - self.inner.as_encoded_bytes().as_ptr() as usize
            }
            None => return false,
        };
        self.inner.truncate(end);
        if !e.is_empty() {
            self.inner.push(".");
            self.inner.push(ext.as_ref());
        }
        true
    }

    pub fn clear(&mut self) {
        self.inner.clear()
    }
}

impl Deref for PathBuf {
    type Target = Path;
    fn deref(&self) -> &Path {
        self.as_path()
    }
}

impl Borrow<Path> for PathBuf {
    fn borrow(&self) -> &Path {
        self.as_path()
    }
}

impl AsRef<Path> for PathBuf {
    fn as_ref(&self) -> &Path {
        self.as_path()
    }
}

impl AsRef<OsStr> for PathBuf {
    fn as_ref(&self) -> &OsStr {
        self.inner.as_os_str()
    }
}

impl Clone for PathBuf {
    fn clone(&self) -> PathBuf {
        PathBuf { inner: self.inner.clone() }
    }
}

impl Default for PathBuf {
    fn default() -> PathBuf {
        PathBuf::new()
    }
}

impl fmt::Debug for PathBuf {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.as_path(), f)
    }
}

impl PartialEq for PathBuf {
    fn eq(&self, other: &PathBuf) -> bool {
        self.as_path() == other.as_path()
    }
}

impl Eq for PathBuf {}

impl PartialEq<Path> for PathBuf {
    fn eq(&self, other: &Path) -> bool {
        self.as_path() == other
    }
}

impl PartialEq<PathBuf> for Path {
    fn eq(&self, other: &PathBuf) -> bool {
        self == other.as_path()
    }
}

impl<'a> PartialEq<&'a Path> for PathBuf {
    fn eq(&self, other: &&'a Path) -> bool {
        self.as_path() == *other
    }
}

impl<'a> PartialEq<PathBuf> for &'a Path {
    fn eq(&self, other: &PathBuf) -> bool {
        *self == other.as_path()
    }
}

impl Ord for PathBuf {
    fn cmp(&self, other: &PathBuf) -> Ordering {
        self.as_path().cmp(other.as_path())
    }
}

impl Hash for PathBuf {
    fn hash<H: Hasher>(&self, h: &mut H) {
        self.as_path().hash(h)
    }
}

impl From<String> for PathBuf {
    fn from(s: String) -> PathBuf {
        PathBuf { inner: OsString::from(s) }
    }
}

impl From<OsString> for PathBuf {
    fn from(s: OsString) -> PathBuf {
        PathBuf { inner: s }
    }
}

impl From<PathBuf> for OsString {
    fn from(p: PathBuf) -> OsString {
        p.inner
    }
}

/// std's `From<&T>` for any `T: AsRef<OsStr>` (&str, &String, &Path, ..).
impl<'a, T: ?Sized + AsRef<OsStr>> From<&'a T> for PathBuf {
    fn from(s: &'a T) -> PathBuf {
        PathBuf { inner: s.as_ref().to_os_string() }
    }
}

impl<P: AsRef<Path>> FromIterator<P> for PathBuf {
    fn from_iter<I: IntoIterator<Item = P>>(iter: I) -> PathBuf {
        let mut buf = PathBuf::new();
        let mut it = iter.into_iter();
        while let Some(p) = it.next() {
            buf.push(p);
        }
        buf
    }
}

/// PartialOrd by components. In a module of its own, as borrow.rs's
/// cow_ord: `Option` here is the prelude's.
mod path_ord {
    use super::super::cmp::{Ord, Ordering, PartialOrd};
    use super::{Path, PathBuf};

    impl PartialOrd for Path {
        fn partial_cmp(&self, other: &Path) -> Option<Ordering> {
            Some(self.cmp(other))
        }
    }

    impl PartialOrd for PathBuf {
        fn partial_cmp(&self, other: &PathBuf) -> Option<Ordering> {
            Some(self.as_path().cmp(other.as_path()))
        }
    }
}
