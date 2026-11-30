//! `std::io` (docs/rsc-m6-plan.md 3.5.4): Error and ErrorKind, Read,
//! BufRead and Write, stdin/stdout/stderr over librsrt (3.5.1), BufReader,
//! BufWriter, Lines, and FmtAdapter, the sink of `write!` into an
//! io::Write (3.5.3). Errors print what rustc's print: an OS error's text
//! is the libc's strerror, and errno numbers map to kinds as std's unix
//! code maps Linux's.

use super::fmt;
use super::intrinsics::{rs_stderr_write, rs_stdin_consume, rs_stdin_fill, rs_stdout_try_flush, rs_stdout_write, rs_strerror, slice_from_raw_parts};
use super::iter::Iterator;
use super::option::Option::{self, None, Some};
use super::result;
use super::result::Result::{Err, Ok};
use super::slice::addr;
use super::str::is_utf8;
use super::string::String;
use super::vec::Vec;

pub type Result<T> = result::Result<T, Error>;

/// rustc's, every variant in its order (so Ord, Hash and Debug agree).
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum ErrorKind {
    NotFound,
    PermissionDenied,
    ConnectionRefused,
    ConnectionReset,
    HostUnreachable,
    NetworkUnreachable,
    ConnectionAborted,
    NotConnected,
    AddrInUse,
    AddrNotAvailable,
    NetworkDown,
    BrokenPipe,
    AlreadyExists,
    WouldBlock,
    NotADirectory,
    IsADirectory,
    DirectoryNotEmpty,
    ReadOnlyFilesystem,
    FilesystemLoop,
    StaleNetworkFileHandle,
    InvalidInput,
    InvalidData,
    TimedOut,
    WriteZero,
    StorageFull,
    NotSeekable,
    QuotaExceeded,
    FileTooLarge,
    ResourceBusy,
    ExecutableFileBusy,
    Deadlock,
    CrossesDevices,
    TooManyLinks,
    InvalidFilename,
    ArgumentListTooLong,
    Interrupted,
    Unsupported,
    UnexpectedEof,
    OutOfMemory,
    InProgress,
    Other,
    Uncategorized,
}

impl ErrorKind {
    fn as_str(&self) -> &'static str {
        match self {
            ErrorKind::NotFound => "entity not found",
            ErrorKind::PermissionDenied => "permission denied",
            ErrorKind::ConnectionRefused => "connection refused",
            ErrorKind::ConnectionReset => "connection reset",
            ErrorKind::HostUnreachable => "host unreachable",
            ErrorKind::NetworkUnreachable => "network unreachable",
            ErrorKind::ConnectionAborted => "connection aborted",
            ErrorKind::NotConnected => "not connected",
            ErrorKind::AddrInUse => "address in use",
            ErrorKind::AddrNotAvailable => "address not available",
            ErrorKind::NetworkDown => "network down",
            ErrorKind::BrokenPipe => "broken pipe",
            ErrorKind::AlreadyExists => "entity already exists",
            ErrorKind::WouldBlock => "operation would block",
            ErrorKind::NotADirectory => "not a directory",
            ErrorKind::IsADirectory => "is a directory",
            ErrorKind::DirectoryNotEmpty => "directory not empty",
            ErrorKind::ReadOnlyFilesystem => "read-only filesystem or storage medium",
            ErrorKind::FilesystemLoop => "filesystem loop or indirection limit (e.g. symlink loop)",
            ErrorKind::StaleNetworkFileHandle => "stale network file handle",
            ErrorKind::InvalidInput => "invalid input parameter",
            ErrorKind::InvalidData => "invalid data",
            ErrorKind::TimedOut => "timed out",
            ErrorKind::WriteZero => "write zero",
            ErrorKind::StorageFull => "no storage space",
            ErrorKind::NotSeekable => "seek on unseekable file",
            ErrorKind::QuotaExceeded => "quota exceeded",
            ErrorKind::FileTooLarge => "file too large",
            ErrorKind::ResourceBusy => "resource busy",
            ErrorKind::ExecutableFileBusy => "executable file busy",
            ErrorKind::Deadlock => "deadlock",
            ErrorKind::CrossesDevices => "cross-device link or rename",
            ErrorKind::TooManyLinks => "too many links",
            ErrorKind::InvalidFilename => "invalid filename",
            ErrorKind::ArgumentListTooLong => "argument list too long",
            ErrorKind::Interrupted => "operation interrupted",
            ErrorKind::Unsupported => "unsupported",
            ErrorKind::UnexpectedEof => "unexpected end of file",
            ErrorKind::OutOfMemory => "out of memory",
            ErrorKind::InProgress => "in progress",
            ErrorKind::Other => "other error",
            ErrorKind::Uncategorized => "uncategorized error",
        }
    }
}

impl fmt::Display for ErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// std's decode_error_kind, over Linux's errno numbers (the board's and
/// the oracle's armv7 musl).
fn decode_error_kind(errno: i32) -> ErrorKind {
    match errno {
        1 | 13 => ErrorKind::PermissionDenied,
        2 => ErrorKind::NotFound,
        4 => ErrorKind::Interrupted,
        7 => ErrorKind::ArgumentListTooLong,
        11 => ErrorKind::WouldBlock,
        12 => ErrorKind::OutOfMemory,
        16 => ErrorKind::ResourceBusy,
        17 => ErrorKind::AlreadyExists,
        18 => ErrorKind::CrossesDevices,
        20 => ErrorKind::NotADirectory,
        21 => ErrorKind::IsADirectory,
        22 => ErrorKind::InvalidInput,
        26 => ErrorKind::ExecutableFileBusy,
        27 => ErrorKind::FileTooLarge,
        28 => ErrorKind::StorageFull,
        29 => ErrorKind::NotSeekable,
        30 => ErrorKind::ReadOnlyFilesystem,
        31 => ErrorKind::TooManyLinks,
        32 => ErrorKind::BrokenPipe,
        35 => ErrorKind::Deadlock,
        36 => ErrorKind::InvalidFilename,
        38 => ErrorKind::Unsupported,
        39 => ErrorKind::DirectoryNotEmpty,
        40 => ErrorKind::FilesystemLoop,
        98 => ErrorKind::AddrInUse,
        99 => ErrorKind::AddrNotAvailable,
        100 => ErrorKind::NetworkDown,
        101 => ErrorKind::NetworkUnreachable,
        103 => ErrorKind::ConnectionAborted,
        104 => ErrorKind::ConnectionReset,
        107 => ErrorKind::NotConnected,
        110 => ErrorKind::TimedOut,
        111 => ErrorKind::ConnectionRefused,
        113 => ErrorKind::HostUnreachable,
        115 => ErrorKind::InProgress,
        116 => ErrorKind::StaleNetworkFileHandle,
        122 => ErrorKind::QuotaExceeded,
        _ => ErrorKind::Uncategorized,
    }
}

/// rustc's reprs. G156's Custom (error.rs's `Error::new` and `other`)
/// keeps the boxed error's Display, Debug and `{:#?}` text, rendered when
/// it is made: the host build has no `Box<dyn Error>` (error.rs).
enum Repr {
    Os(i32),
    Simple(ErrorKind),
    Message(ErrorKind, &'static str),
    #[allow(dead_code)] // (made only by error.rs, which the host build hasn't)
    Custom(ErrorKind, String, String, String),
}

pub struct Error {
    repr: Repr,
}

impl Error {
    pub fn from_raw_os_error(code: i32) -> Error {
        Error { repr: Repr::Os(code) }
    }

    pub fn raw_os_error(&self) -> Option<i32> {
        match self.repr {
            Repr::Os(c) => Some(c),
            _ => None,
        }
    }

    pub fn kind(&self) -> ErrorKind {
        match self.repr {
            Repr::Os(c) => decode_error_kind(c),
            Repr::Simple(k) => k,
            Repr::Message(k, _) => k,
            Repr::Custom(k, _, _, _) => k,
        }
    }

    pub(crate) fn msg(kind: ErrorKind, message: &'static str) -> Error {
        Error { repr: Repr::Message(kind, message) }
    }

    /// G156: error.rs's `new`, the inner error's Display, Debug and
    /// alternate Debug.
    #[allow(dead_code)]
    pub(crate) fn custom(kind: ErrorKind, display: String, debug: String, pretty: String) -> Error {
        Error { repr: Repr::Custom(kind, display, debug, pretty) }
    }
}

/// libc's text for `code`.
fn os_message(code: i32) -> &'static str {
    let mut n = 0;
    unsafe {
        // G24: no `&mut` to `*mut` coercion at a call, so the cast is explicit
        let p = rs_strerror(code, &mut n as *mut usize);
        super::intrinsics::str_from_utf8_unchecked(slice_from_raw_parts(p, n))
    }
}

/// A runtime result (3.5.1): n, or -errno.
pub(crate) fn os_result(r: i32) -> Result<usize> {
    if r < 0 { Err(Error::from_raw_os_error(-r)) } else { Ok(r as usize) }
}

impl From<ErrorKind> for Error {
    fn from(kind: ErrorKind) -> Error {
        Error { repr: Repr::Simple(kind) }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.repr {
            Repr::Os(c) => write!(f, "{} (os error {})", os_message(*c), c),
            Repr::Simple(k) => f.write_str(k.as_str()),
            Repr::Message(_, m) => f.write_str(m),
            // the inner error's (a StringError's pads, as here)
            Repr::Custom(_, d, _, _) => f.pad(d.as_str()),
        }
    }
}

impl fmt::Debug for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.repr {
            Repr::Os(c) => write!(f, "Os {{ code: {}, kind: {:?}, message: {:?} }}", c, decode_error_kind(*c), os_message(*c)),
            Repr::Simple(k) => write!(f, "Kind({:?})", k),
            Repr::Message(k, m) => write!(f, "Error {{ kind: {:?}, message: {:?} }}", k, m),
            // rustc's derived `Custom { kind, error }`, the error as rendered
            Repr::Custom(k, _, d, p) => f.debug_struct("Custom").field("kind", k).field("error", &Rendered(d.as_str(), p.as_str())).finish(),
        }
    }
}

/// A Custom error's Debug text: `{:?}`'s, or `{:#?}`'s (indented by the
/// struct's PadAdapter, as the error's own would be).
struct Rendered<'a>(&'a str, &'a str);

impl<'a> fmt::Debug for Rendered<'a> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(if f.alternate() { self.1 } else { self.0 })
    }
}

fn invalid_utf8() -> Error {
    Error::msg(ErrorKind::InvalidData, "stream did not contain valid UTF-8")
}

fn interrupted(e: &Error) -> bool {
    e.kind() == ErrorKind::Interrupted
}

// ---- Read ----

pub trait Read {
    fn read(&mut self, buf: &mut [u8]) -> Result<usize>;

    fn read_to_end(&mut self, buf: &mut Vec<u8>) -> Result<usize> {
        read_to_end_of(self, buf)
    }

    fn read_to_string(&mut self, buf: &mut String) -> Result<usize> {
        append_to_string(buf, |v: &mut Vec<u8>| self.read_to_end(v))
    }

    /// G145: rustc's default_read_exact.
    fn read_exact(&mut self, buf: &mut [u8]) -> Result<()> {
        read_exact_of(self, buf)
    }
}

/// rustc's Error::READ_EXACT_EOF.
fn read_exact_eof() -> Error {
    Error::msg(ErrorKind::UnexpectedEof, "failed to fill whole buffer")
}

/// rustc's default_read_exact: `read` until `buf` is full; an Interrupted
/// read is retried, any other error returned at once; a read of 0 first
/// is UnexpectedEof (what was read stays in `buf`).
fn read_exact_of<R: Read + ?Sized>(r: &mut R, buf: &mut [u8]) -> Result<()> {
    let mut done = 0;
    while done < buf.len() {
        match r.read(&mut buf[done..]) {
            Ok(0) => break,
            Ok(n) => done += n,
            Err(e) => {
                if !interrupted(&e) {
                    return Err(e);
                }
            }
        }
    }
    if done < buf.len() { Err(read_exact_eof()) } else { Ok(()) }
}

/// Reads into `buf`'s spare room (at least 32 bytes, grown as Vec grows)
/// until a read returns 0; an Interrupted read is retried.
fn read_to_end_of<R: Read + ?Sized>(r: &mut R, buf: &mut Vec<u8>) -> Result<usize> {
    let start = buf.len();
    loop {
        let len = buf.len();
        if buf.capacity() - len < 32 {
            buf.reserve(32);
        }
        let room = buf.capacity() - len;
        buf.resize(len + room, 0);
        let got = r.read(&mut buf.as_mut_slice()[len..]);
        match got {
            Ok(0) => {
                buf.truncate(len);
                return Ok(len - start);
            }
            Ok(n) => buf.truncate(len + n),
            Err(e) => {
                buf.truncate(len);
                if !interrupted(&e) {
                    return Err(e);
                }
            }
        }
    }
}

/// rustc's append_to_string: `f` appends to the String's bytes; if what it
/// appended isn't UTF-8, the String goes back to what it was and the
/// result is `f`'s error, or else InvalidData.
fn append_to_string<F: FnOnce(&mut Vec<u8>) -> Result<usize>>(buf: &mut String, f: F) -> Result<usize> {
    let v = unsafe { buf.as_mut_vec() };
    let old = v.len();
    let r = f(v);
    if is_utf8(&v.as_slice()[old..]) {
        r
    } else {
        v.truncate(old);
        match r {
            Err(e) => Err(e),
            Ok(_) => Err(invalid_utf8()),
        }
    }
}

/// `io::read_to_string(reader)`.
pub fn read_to_string<R: Read>(reader: R) -> Result<String> {
    let mut r = reader;
    let mut s = String::new();
    match r.read_to_string(&mut s) {
        Ok(_) => Ok(s),
        Err(e) => Err(e),
    }
}

/// Reading takes the slice's front.
impl<'a> Read for &'a [u8] {
    fn read(&mut self, buf: &mut [u8]) -> Result<usize> {
        let n = if buf.len() < self.len() { buf.len() } else { self.len() };
        buf[..n].copy_from_slice(&self[..n]);
        *self = &self[n..];
        Ok(n)
    }

    fn read_to_end(&mut self, buf: &mut Vec<u8>) -> Result<usize> {
        let n = self.len();
        buf.extend_from_slice(*self);
        *self = &self[n..];
        Ok(n)
    }

    /// rustc's: all of it, or (not UTF-8) none of it.
    fn read_to_string(&mut self, buf: &mut String) -> Result<usize> {
        if !is_utf8(*self) {
            return Err(invalid_utf8());
        }
        let n = self.len();
        unsafe { buf.as_mut_vec() }.extend_from_slice(*self);
        *self = &self[n..];
        Ok(n)
    }

    /// rustc's: too short, and the slice is used up with nothing copied.
    fn read_exact(&mut self, buf: &mut [u8]) -> Result<()> {
        if buf.len() > self.len() {
            *self = &self[self.len()..];
            return Err(read_exact_eof());
        }
        let n = buf.len();
        buf.copy_from_slice(&self[..n]);
        *self = &self[n..];
        Ok(())
    }
}

/// core's: each forwards.
impl<R: Read + ?Sized> Read for &mut R {
    fn read(&mut self, buf: &mut [u8]) -> Result<usize> {
        (**self).read(buf)
    }
    fn read_to_end(&mut self, buf: &mut Vec<u8>) -> Result<usize> {
        (**self).read_to_end(buf)
    }
    fn read_to_string(&mut self, buf: &mut String) -> Result<usize> {
        (**self).read_to_string(buf)
    }
    fn read_exact(&mut self, buf: &mut [u8]) -> Result<()> {
        (**self).read_exact(buf)
    }
}

// ---- BufRead ----

pub trait BufRead: Read {
    fn fill_buf(&mut self) -> Result<&[u8]>;

    fn consume(&mut self, amt: usize);

    fn read_until(&mut self, byte: u8, buf: &mut Vec<u8>) -> Result<usize> {
        read_until_of(self, byte, buf)
    }

    fn read_line(&mut self, buf: &mut String) -> Result<usize> {
        append_to_string(buf, |v: &mut Vec<u8>| read_until_of(self, b'\n', v))
    }

    fn lines(self) -> Lines<Self>
    where
        Self: Sized,
    {
        Lines { buf: self }
    }
}

/// rustc's read_until: each buffer's bytes up to and including `delim`.
fn read_until_of<R: BufRead + ?Sized>(r: &mut R, delim: u8, buf: &mut Vec<u8>) -> Result<usize> {
    let mut read = 0;
    loop {
        let (done, used) = {
            let available = match r.fill_buf() {
                Ok(b) => b,
                Err(e) => {
                    if interrupted(&e) {
                        continue;
                    }
                    return Err(e);
                }
            };
            let mut i = 0;
            while i < available.len() && available[i] != delim {
                i += 1;
            }
            if i < available.len() {
                buf.extend_from_slice(&available[..i + 1]);
                (true, i + 1)
            } else {
                buf.extend_from_slice(available);
                (false, available.len())
            }
        };
        r.consume(used);
        read += used;
        if done || used == 0 {
            return Ok(read);
        }
    }
}

impl<'a> BufRead for &'a [u8] {
    fn fill_buf(&mut self) -> Result<&[u8]> {
        Ok(*self)
    }

    fn consume(&mut self, amt: usize) {
        *self = &self[amt..];
    }
}

/// `lines()`: each line without its `\n` or `\r\n`.
impl<B: BufRead + ?Sized> BufRead for &mut B {
    fn fill_buf(&mut self) -> Result<&[u8]> {
        (**self).fill_buf()
    }
    fn consume(&mut self, amt: usize) {
        (**self).consume(amt)
    }
    fn read_until(&mut self, byte: u8, buf: &mut Vec<u8>) -> Result<usize> {
        (**self).read_until(byte, buf)
    }
    fn read_line(&mut self, buf: &mut String) -> Result<usize> {
        (**self).read_line(buf)
    }
}

pub struct Lines<B> {
    buf: B,
}

impl<B: BufRead> Iterator for Lines<B> {
    type Item = Result<String>;
    fn next(&mut self) -> Option<Result<String>> {
        let mut s = String::new();
        match self.buf.read_line(&mut s) {
            Ok(0) => None,
            Ok(_) => {
                let b = s.as_bytes();
                let mut n = b.len();
                if n > 0 && b[n - 1] == b'\n' {
                    n -= 1;
                    if n > 0 && b[n - 1] == b'\r' {
                        n -= 1;
                    }
                }
                s.truncate(n);
                Some(Ok(s))
            }
            Err(e) => Some(Err(e)),
        }
    }
}

// ---- Write ----

pub trait Write {
    fn write(&mut self, buf: &[u8]) -> Result<usize>;

    fn flush(&mut self) -> Result<()>;

    fn write_all(&mut self, buf: &[u8]) -> Result<()> {
        let mut b = buf;
        while b.len() > 0 {
            match self.write(b) {
                Ok(0) => return Err(Error::msg(ErrorKind::WriteZero, "failed to write whole buffer")),
                Ok(n) => b = &b[n..],
                Err(e) => {
                    if !interrupted(&e) {
                        return Err(e);
                    }
                }
            }
        }
        Ok(())
    }
}

impl<W: Write + ?Sized> Write for &mut W {
    fn write(&mut self, buf: &[u8]) -> Result<usize> {
        (**self).write(buf)
    }
    fn flush(&mut self) -> Result<()> {
        (**self).flush()
    }
    fn write_all(&mut self, buf: &[u8]) -> Result<()> {
        (**self).write_all(buf)
    }
}

impl Write for Vec<u8> {
    fn write(&mut self, buf: &[u8]) -> Result<usize> {
        self.extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> Result<()> {
        Ok(())
    }
}

/// The sink of `write!(w, ..)` for an io::Write `w` (3.5.3): write_str
/// is write_all, keeping the io::Error. (The bound is on the impls, as
/// contract 3.5.3 has it.)
pub struct FmtAdapter<'a, W> {
    inner: &'a mut W,
    error: Result<()>,
}

impl<'a, W: Write> FmtAdapter<'a, W> {
    pub fn new(inner: &'a mut W) -> FmtAdapter<'a, W> {
        FmtAdapter { inner, error: Ok(()) }
    }

    /// rustc 1.97's write_fmt: the io::Error, or a panic when a Display
    /// impl failed while the stream didn't.
    pub fn finish(self, r: fmt::Result) -> Result<()> {
        if r.is_ok() {
            return Ok(());
        }
        match self.error {
            Err(e) => Err(e),
            Ok(()) => panic!("a formatting trait implementation returned an error when the underlying stream did not"),
        }
    }
}

/// In a module of its own: `Ok` and `Err` here are the prelude's, the
/// ones fmt::Result has (core's in the host build).
mod adapter {
    use super::super::fmt;
    use super::super::result::Result as R;
    use super::{FmtAdapter, Write};

    impl<'a, W: Write> fmt::Write for FmtAdapter<'a, W> {
        fn write_str(&mut self, s: &str) -> fmt::Result {
            match self.inner.write_all(s.as_bytes()) {
                R::Ok(()) => Ok(()),
                R::Err(e) => {
                    self.error = R::Err(e);
                    Err(fmt::Error)
                }
            }
        }
    }
}

// ---- stdin, stdout, stderr ----

/// The process's stdin: one buffer, librsrt's (rustc's is a BufReader
/// behind a Mutex; a lock here is free).
pub struct Stdin {}

pub fn stdin() -> Stdin {
    Stdin {}
}

pub struct StdinLock<'a> {
    _life: Option<&'a ()>,
}

impl Stdin {
    pub fn lock(&self) -> StdinLock<'static> {
        StdinLock { _life: None }
    }

    pub fn read_line(&self, buf: &mut String) -> Result<usize> {
        self.lock().read_line(buf)
    }

    pub fn lines(self) -> Lines<StdinLock<'static>> {
        self.lock().lines()
    }
}

impl Read for Stdin {
    fn read(&mut self, buf: &mut [u8]) -> Result<usize> {
        self.lock().read(buf)
    }
}

impl<'a> BufRead for StdinLock<'a> {
    fn fill_buf(&mut self) -> Result<&[u8]> {
        let mut n = 0;
        // G24: no `&mut` to `*mut` coercion at a call, so the cast is explicit
        let p = unsafe { rs_stdin_fill(&mut n as *mut usize) };
        if addr(p as *mut u8) == 0 {
            return Err(Error::from_raw_os_error(n as i32));
        }
        Ok(unsafe { slice_from_raw_parts(p, n) })
    }

    fn consume(&mut self, amt: usize) {
        rs_stdin_consume(amt)
    }
}

/// From the buffer: what's there, refilled when empty.
impl<'a> Read for StdinLock<'a> {
    fn read(&mut self, buf: &mut [u8]) -> Result<usize> {
        let n = {
            let b = match self.fill_buf() {
                Ok(b) => b,
                Err(e) => return Err(e),
            };
            let n = if buf.len() < b.len() { buf.len() } else { b.len() };
            buf[..n].copy_from_slice(&b[..n]);
            n
        };
        self.consume(n);
        Ok(n)
    }
}

/// print!'s line buffer: the two interleave in order.
pub struct Stdout {}

pub fn stdout() -> Stdout {
    Stdout {}
}

pub struct StdoutLock<'a> {
    _life: Option<&'a ()>,
}

impl Stdout {
    pub fn lock(&self) -> StdoutLock<'static> {
        StdoutLock { _life: None }
    }
}

fn stdout_write(buf: &[u8]) -> Result<usize> {
    os_result(unsafe { rs_stdout_write(buf as *const [u8] as *const u8, buf.len()) })
}

fn stdout_flush() -> Result<()> {
    match os_result(rs_stdout_try_flush()) {
        Ok(_) => Ok(()),
        Err(e) => Err(e),
    }
}

impl Write for Stdout {
    fn write(&mut self, buf: &[u8]) -> Result<usize> {
        stdout_write(buf)
    }

    fn flush(&mut self) -> Result<()> {
        stdout_flush()
    }
}

impl<'a> Write for StdoutLock<'a> {
    fn write(&mut self, buf: &[u8]) -> Result<usize> {
        stdout_write(buf)
    }

    fn flush(&mut self) -> Result<()> {
        stdout_flush()
    }
}

/// Unbuffered, as rustc's.
pub struct Stderr {}

pub fn stderr() -> Stderr {
    Stderr {}
}

impl Write for Stderr {
    fn write(&mut self, buf: &[u8]) -> Result<usize> {
        os_result(unsafe { rs_stderr_write(buf as *const [u8] as *const u8, buf.len()) })
    }

    fn flush(&mut self) -> Result<()> {
        Ok(())
    }
}

// ---- BufReader, BufWriter ----

/// rustc's DEFAULT_BUF_SIZE.
fn buf_size() -> usize {
    8 * 1024
}

/// An 8 KiB buffer over `inner` (no bound on the struct, as rustc's).
pub struct BufReader<R> {
    inner: R,
    buf: Vec<u8>,
    pos: usize,
    filled: usize,
}

impl<R: Read> BufReader<R> {
    pub fn new(inner: R) -> BufReader<R> {
        let mut buf = Vec::with_capacity(buf_size());
        buf.resize(buf_size(), 0);
        BufReader { inner, buf, pos: 0, filled: 0 }
    }

    pub fn get_ref(&self) -> &R {
        &self.inner
    }

    pub fn get_mut(&mut self) -> &mut R {
        &mut self.inner
    }

    pub fn into_inner(self) -> R {
        self.inner
    }
}

impl<R: Read> Read for BufReader<R> {
    /// rustc's: a read at least as big as the buffer, with the buffer
    /// empty, goes straight to `inner`.
    fn read(&mut self, buf: &mut [u8]) -> Result<usize> {
        if self.pos == self.filled && buf.len() >= self.buf.len() {
            self.pos = 0;
            self.filled = 0;
            return self.inner.read(buf);
        }
        let n = {
            let b = match self.fill_buf() {
                Ok(b) => b,
                Err(e) => return Err(e),
            };
            let n = if buf.len() < b.len() { buf.len() } else { b.len() };
            buf[..n].copy_from_slice(&b[..n]);
            n
        };
        self.consume(n);
        Ok(n)
    }

    /// rustc's: what's buffered, then `inner`'s read_to_end.
    fn read_to_end(&mut self, buf: &mut Vec<u8>) -> Result<usize> {
        let n = self.filled - self.pos;
        buf.extend_from_slice(&self.buf.as_slice()[self.pos..self.filled]);
        self.pos = 0;
        self.filled = 0;
        match self.inner.read_to_end(buf) {
            Ok(m) => Ok(n + m),
            Err(e) => Err(e),
        }
    }

    /// rustc's: from the buffer when it holds enough, else the default.
    fn read_exact(&mut self, buf: &mut [u8]) -> Result<()> {
        let n = buf.len();
        if self.filled - self.pos >= n {
            buf.copy_from_slice(&self.buf.as_slice()[self.pos..self.pos + n]);
            self.pos += n;
            return Ok(());
        }
        read_exact_of(self, buf)
    }
}

impl<R: Read> BufRead for BufReader<R> {
    fn fill_buf(&mut self) -> Result<&[u8]> {
        if self.pos >= self.filled {
            let n = match self.inner.read(self.buf.as_mut_slice()) {
                Ok(n) => n,
                Err(e) => return Err(e),
            };
            self.pos = 0;
            self.filled = n;
        }
        Ok(&self.buf.as_slice()[self.pos..self.filled])
    }

    fn consume(&mut self, amt: usize) {
        let p = self.pos + amt;
        self.pos = if p < self.filled { p } else { self.filled };
    }
}

/// An 8 KiB buffer in front of `inner`, written out when full, on flush
/// and on drop (rustc's, which ignores a drop's error).
pub struct BufWriter<W: Write> {
    inner: W,
    buf: Vec<u8>,
    panicked: bool,
}

/// rustc's flush_buf: the buffered bytes to `inner` until they're out.
fn flush_buf<W: Write>(w: &mut BufWriter<W>) -> Result<()> {
    let mut done = 0;
    let len = w.buf.len();
    let mut ret = Ok(());
    while done < len {
        w.panicked = true;
        let r = w.inner.write(&w.buf.as_slice()[done..]);
        w.panicked = false;
        match r {
            Ok(0) => {
                ret = Err(Error::msg(ErrorKind::WriteZero, "failed to write the buffered data"));
                break;
            }
            Ok(n) => done += n,
            Err(e) => {
                if !interrupted(&e) {
                    ret = Err(e);
                    break;
                }
            }
        }
    }
    // the written bytes leave the buffer, as rustc's BufGuard does
    let mut i = done;
    while i < len {
        let b = w.buf[i];
        w.buf[i - done] = b;
        i += 1;
    }
    w.buf.truncate(len - done);
    ret
}

impl<W: Write> BufWriter<W> {
    pub fn new(inner: W) -> BufWriter<W> {
        BufWriter { inner, buf: Vec::with_capacity(buf_size()), panicked: false }
    }

    pub fn get_ref(&self) -> &W {
        &self.inner
    }

    pub fn get_mut(&mut self) -> &mut W {
        &mut self.inner
    }
}

impl<W: Write> Write for BufWriter<W> {
    fn write(&mut self, buf: &[u8]) -> Result<usize> {
        if self.buf.len() + buf.len() > self.buf.capacity() {
            match flush_buf(self) {
                Ok(()) => {}
                Err(e) => return Err(e),
            }
        }
        if buf.len() >= self.buf.capacity() {
            self.panicked = true;
            let r = self.inner.write(buf);
            self.panicked = false;
            r
        } else {
            self.buf.extend_from_slice(buf);
            Ok(buf.len())
        }
    }

    fn write_all(&mut self, buf: &[u8]) -> Result<()> {
        if self.buf.len() + buf.len() > self.buf.capacity() {
            match flush_buf(self) {
                Ok(()) => {}
                Err(e) => return Err(e),
            }
        }
        if buf.len() >= self.buf.capacity() {
            self.panicked = true;
            let r = self.inner.write_all(buf);
            self.panicked = false;
            r
        } else {
            self.buf.extend_from_slice(buf);
            Ok(())
        }
    }

    fn flush(&mut self) -> Result<()> {
        match flush_buf(self) {
            Ok(()) => self.inner.flush(),
            Err(e) => Err(e),
        }
    }
}

impl<W: Write> Drop for BufWriter<W> {
    fn drop(&mut self) {
        if !self.panicked {
            let _ = flush_buf(self);
        }
    }
}
