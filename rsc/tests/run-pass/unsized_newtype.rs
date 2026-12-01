//@ milestone: M6
// G234: unsized newtype structs (std's Path { inner: OsStr }): &Path is a fat
// pointer with the tail's length; casts in, the tail field out, derives
use std::ops::Deref;
#[derive(Debug, PartialEq, Eq)]
struct OsStr { inner: [u8] }
#[derive(Debug, PartialEq, Eq)]
struct Path { inner: OsStr }
struct PathBuf { inner: Vec<u8> }
impl OsStr {
    fn new<S: AsRef<str> + ?Sized>(s: &S) -> &OsStr { Self::from_bytes(s.as_ref().as_bytes()) }
    fn from_bytes(b: &[u8]) -> &OsStr { unsafe { &*(b as *const [u8] as *const OsStr) } }
    fn as_bytes(&self) -> &[u8] { &self.inner }
    fn len(&self) -> usize { self.inner.len() }
}
impl Path {
    fn new<S: AsRef<OsStr> + ?Sized>(s: &S) -> &Path { unsafe { &*(s.as_ref() as *const OsStr as *const Path) } }
    fn as_os_str(&self) -> &OsStr { &self.inner }
    fn file_name(&self) -> Option<&OsStr> {
        let b = self.inner.as_bytes();
        let i = b.iter().rposition(|&c| c == b'/').map_or(0, |i| i + 1);
        if i == b.len() { None } else { Some(OsStr::from_bytes(&b[i..])) }
    }
    fn to_path_buf(&self) -> PathBuf { PathBuf { inner: self.inner.inner.to_vec() } }
}
impl AsRef<OsStr> for str { fn as_ref(&self) -> &OsStr { OsStr::new(self) } }
impl AsRef<OsStr> for OsStr { fn as_ref(&self) -> &OsStr { self } }
impl AsRef<Path> for Path { fn as_ref(&self) -> &Path { self } }
impl Deref for PathBuf { type Target = Path; fn deref(&self) -> &Path { Path::new(OsStr::from_bytes(&self.inner)) } }
struct Hdr { n: u32, data: [u16] }
fn hdr(w: &[u16]) -> &Hdr { unsafe { &*(w as *const [u16] as *const Hdr) } }
fn main() {
    let p = Path::new("/usr/lib/libc.so");
    println!("{}", p.as_os_str().len());
    println!("{:?}", core::str::from_utf8(p.file_name().unwrap().as_bytes()).unwrap());
    let q = p.to_path_buf();
    println!("{} {}", q.as_os_str().len(), q.file_name() == p.file_name());
    println!("{}", Path::new("/") .file_name().is_none());
    println!("{}", core::mem::size_of::<&Path>());
    let ws = [7u16, 0, 1, 2, 3, 4];
    let h = hdr(&ws[..2]);
    // the slice length counts u16s after a 4-byte prefix: 4 words -> n, then [u16] of len 4
    println!("{} {}", h.n, h.data.len());
    let r: &Path = &q;
    println!("{:?}", r == p);
}
