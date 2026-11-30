//! `std::fs` (docs/rsc-m6-plan.md 3.5.4): File and the whole-file
//! helpers, over librsrt's open/read/write/close/unlink (3.5.1). A path is
//! an `AsPath` (`&str`, `String`, `&String`): rsc has no `Path` yet (it is
//! a custom DST). A path with a NUL in it fails as rustc's does, before
//! any system call.

use super::intrinsics::{rs_close, rs_open, rs_read, rs_unlink, rs_write_fd};
use super::io::{self, os_result, Error, ErrorKind, Read, Write};
use super::result::Result::{Err, Ok};
use super::string::String;
use super::vec::Vec;

/// What a path argument can be (std's `AsRef<Path>`).
pub trait AsPath {
    fn path_bytes(&self) -> &[u8];
}

impl<'a> AsPath for &'a str {
    fn path_bytes(&self) -> &[u8] {
        self.as_bytes()
    }
}

impl AsPath for String {
    fn path_bytes(&self) -> &[u8] {
        self.as_bytes()
    }
}

impl<'a> AsPath for &'a String {
    fn path_bytes(&self) -> &[u8] {
        self.as_bytes()
    }
}

/// fs::write's contents (std's `AsRef<[u8]>`, which rsc's std::convert
/// doesn't have): str, String, `[u8]` and `Vec<u8>`.
pub trait AsBytes {
    fn contents(&self) -> &[u8];
}

impl<'a> AsBytes for &'a str {
    fn contents(&self) -> &[u8] {
        self.as_bytes()
    }
}

impl AsBytes for String {
    fn contents(&self) -> &[u8] {
        self.as_bytes()
    }
}

impl<'a> AsBytes for &'a String {
    fn contents(&self) -> &[u8] {
        self.as_bytes()
    }
}

impl<'a> AsBytes for &'a [u8] {
    fn contents(&self) -> &[u8] {
        *self
    }
}

impl AsBytes for Vec<u8> {
    fn contents(&self) -> &[u8] {
        self.as_slice()
    }
}

impl<'a> AsBytes for &'a Vec<u8> {
    fn contents(&self) -> &[u8] {
        self.as_slice()
    }
}

/// `p`, or rustc's error for a NUL in it.
fn checked(p: &[u8]) -> io::Result<&[u8]> {
    let mut i = 0;
    while i < p.len() {
        if p[i] == 0 {
            return Err(Error::msg(ErrorKind::InvalidInput, "file name contained an unexpected NUL byte"));
        }
        i += 1;
    }
    Ok(p)
}

/// An open file; closed when dropped.
pub struct File {
    fd: i32,
}

/// rs_open's modes: 0 read, 1 write (create, truncate), 2 append
/// (create); 0x100 | OpenOptions' bits (3.5.1).
fn open_mode(path: &[u8], mode: u32) -> io::Result<File> {
    let p = match checked(path) {
        Ok(p) => p,
        Err(e) => return Err(e),
    };
    match os_result(unsafe { rs_open(p as *const [u8] as *const u8, p.len(), mode) }) {
        Ok(fd) => Ok(File { fd: fd as i32 }),
        Err(e) => Err(e),
    }
}

impl File {
    pub fn open<P: AsPath>(path: P) -> io::Result<File> {
        open_mode(path.path_bytes(), 0)
    }

    pub fn create<P: AsPath>(path: P) -> io::Result<File> {
        open_mode(path.path_bytes(), 1)
    }

    pub fn options() -> OpenOptions {
        OpenOptions::new()
    }
}

/// G92: std's builder. rustc 1.97's two checks are made here, with its
/// InvalidInput messages; then rs_open takes `0x100 | bits` (read 1,
/// write 2, append 4, truncate 8, create 16, create_new 32) and maps them
/// as std's unix fs.rs does.
#[derive(Clone)]
pub struct OpenOptions {
    read: bool,
    write: bool,
    append: bool,
    truncate: bool,
    create: bool,
    create_new: bool,
}

impl OpenOptions {
    pub fn new() -> OpenOptions {
        OpenOptions { read: false, write: false, append: false, truncate: false, create: false, create_new: false }
    }

    pub fn read(&mut self, read: bool) -> &mut OpenOptions {
        self.read = read;
        self
    }

    pub fn write(&mut self, write: bool) -> &mut OpenOptions {
        self.write = write;
        self
    }

    pub fn append(&mut self, append: bool) -> &mut OpenOptions {
        self.append = append;
        self
    }

    pub fn truncate(&mut self, truncate: bool) -> &mut OpenOptions {
        self.truncate = truncate;
        self
    }

    pub fn create(&mut self, create: bool) -> &mut OpenOptions {
        self.create = create;
        self
    }

    pub fn create_new(&mut self, create_new: bool) -> &mut OpenOptions {
        self.create_new = create_new;
        self
    }

    pub fn open<P: AsPath>(&self, path: P) -> io::Result<File> {
        let (r, w, a, t, c, n) = (self.read, self.write, self.append, self.truncate, self.create, self.create_new);
        // rustc 1.97's checks (unix get_access_mode, then
        // get_creation_mode), with its messages
        if !r && !w && !a && !t && !c && !n {
            return Err(io::Error::msg(io::ErrorKind::InvalidInput, "must specify at least one of read, write, or append access"));
        }
        let needs_write = if !a { !w && (t || c || n) } else { t && !n };
        if needs_write {
            return Err(io::Error::msg(io::ErrorKind::InvalidInput, "creating or truncating a file requires write or append access"));
        }
        let bits = r as u32 | (w as u32) << 1 | (a as u32) << 2 | (t as u32) << 3 | (c as u32) << 4 | (n as u32) << 5;
        open_mode(path.path_bytes(), 0x100 | bits)
    }
}

impl Read for File {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        os_result(unsafe { rs_read(self.fd, buf as *mut [u8] as *mut u8, buf.len()) })
    }
}

impl Write for File {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        os_result(unsafe { rs_write_fd(self.fd, buf as *const [u8] as *const u8, buf.len()) })
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Drop for File {
    fn drop(&mut self) {
        rs_close(self.fd);
    }
}

// (matches, not `?`: the host build's Result is std-lite's own)

pub fn read_to_string<P: AsPath>(path: P) -> io::Result<String> {
    let mut f = match File::open(path) {
        Ok(f) => f,
        Err(e) => return Err(e),
    };
    let mut s = String::new();
    match f.read_to_string(&mut s) {
        Ok(_) => Ok(s),
        Err(e) => Err(e),
    }
}

pub fn read<P: AsPath>(path: P) -> io::Result<Vec<u8>> {
    let mut f = match File::open(path) {
        Ok(f) => f,
        Err(e) => return Err(e),
    };
    let mut v = Vec::new();
    match f.read_to_end(&mut v) {
        Ok(_) => Ok(v),
        Err(e) => Err(e),
    }
}

pub fn write<P: AsPath, C: AsBytes>(path: P, contents: C) -> io::Result<()> {
    match File::create(path) {
        Ok(mut f) => f.write_all(contents.contents()),
        Err(e) => Err(e),
    }
}

pub fn remove_file<P: AsPath>(path: P) -> io::Result<()> {
    let p = match checked(path.path_bytes()) {
        Ok(p) => p,
        Err(e) => return Err(e),
    };
    match os_result(unsafe { rs_unlink(p as *const [u8] as *const u8, p.len()) }) {
        Ok(_) => Ok(()),
        Err(e) => Err(e),
    }
}
