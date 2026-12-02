//! std-lite's source (`rsc/std/*.rs`, workstream H), embedded: each
//! `NAME.rs` is the module `std::NAME` (docs/rsc-m5-sema.md section 3).
//! `std/host/` is the host build's and is not embedded. A file added to
//! `rsc/std/` goes in this list too (a unit test checks).

/// Source `$s` as embedded: without the spaces that begin its lines, and
/// without its whole-line `//` comments (the newlines, and so line
/// numbers, kept; about 7 KiB of board text). Columns in std-lite's own
/// diagnostics shift; std-lite has no string literal spanning lines.
macro_rules! squeezed {
    ($s:expr) => {{
        const S: &[u8] = $s;
        const OUT: [u8; squeeze_len(S)] = squeeze::<{ squeeze_len(S) }>(S);
        &OUT
    }};
}

/// The length of `s` squeezed.
const fn squeeze_len(s: &[u8]) -> usize {
    let (mut i, mut n) = (0, 0);
    while i < s.len() {
        let (next, keep) = squeeze_at(s, i);
        if keep {
            n += 1;
        }
        i = next;
    }
    n
}

/// `s` squeezed (N: `squeeze_len(s)`).
const fn squeeze<const N: usize>(s: &[u8]) -> [u8; N] {
    let mut out = [0u8; N];
    let (mut i, mut n) = (0, 0);
    while i < s.len() {
        let (next, keep) = squeeze_at(s, i);
        if keep {
            out[n] = s[i];
            n += 1;
        }
        i = next;
    }
    out
}

/// At `s[i]`: the next index and whether `s[i]` is kept. At a line's
/// start its spaces go, and a `//` comment up to the newline.
const fn squeeze_at(s: &[u8], i: usize) -> (usize, bool) {
    let bol = i == 0 || s[i - 1] == b'\n';
    if !bol {
        return (i + 1, true);
    }
    let mut j = i;
    while j < s.len() && s[j] == b' ' {
        j += 1;
    }
    if j + 1 < s.len() && s[j] == b'/' && s[j + 1] == b'/' {
        while j < s.len() && s[j] != b'\n' {
            j += 1;
        }
    }
    // a line's first kept byte is handled as not at a line start
    if j > i {
        return (j, false);
    }
    (i + 1, true)
}

/// (module name, source), in a fixed order: their FileIds follow it.
/// Host only (`-Z build-std`, `-Z std=source`): the board's rsc imports
/// std from std.rmeta (docs/rsc-m5-rmeta.md), so none of it is there.
#[cfg(feature = "board")]
pub static STD_FILES: &[(&str, &[u8])] = &[];
#[cfg(not(feature = "board"))]
pub static STD_FILES: &[(&str, &[u8])] = &[
    ("array", squeezed!(include_bytes!("../../std/array.rs"))),
    ("borrow", squeezed!(include_bytes!("../../std/borrow.rs"))),
    ("boxed", squeezed!(include_bytes!("../../std/boxed.rs"))),
    ("cell", squeezed!(include_bytes!("../../std/cell.rs"))),
    ("char", squeezed!(include_bytes!("../../std/char.rs"))),
    ("collections", squeezed!(include_bytes!("../../std/collections.rs"))),
    ("env", squeezed!(include_bytes!("../../std/env.rs"))),
    ("error", squeezed!(include_bytes!("../../std/error.rs"))),
    ("f32", squeezed!(include_bytes!("../../std/f32.rs"))),
    ("f64", squeezed!(include_bytes!("../../std/f64.rs"))),
    ("ffi", squeezed!(include_bytes!("../../std/ffi.rs"))),
    ("fmt", squeezed!(include_bytes!("../../std/fmt.rs"))),
    ("fs", squeezed!(include_bytes!("../../std/fs.rs"))),
    ("hash", squeezed!(include_bytes!("../../std/hash.rs"))),
    ("io", squeezed!(include_bytes!("../../std/io.rs"))),
    ("iter", squeezed!(include_bytes!("../../std/iter.rs"))),
    ("marker", squeezed!(include_bytes!("../../std/marker.rs"))),
    ("mem", squeezed!(include_bytes!("../../std/mem.rs"))),
    ("num", squeezed!(include_bytes!("../../std/num.rs"))),
    ("option", squeezed!(include_bytes!("../../std/option.rs"))),
    ("path", squeezed!(include_bytes!("../../std/path.rs"))),
    ("prelude", squeezed!(include_bytes!("../../std/prelude.rs"))),
    ("ptr", squeezed!(include_bytes!("../../std/ptr.rs"))),
    ("rc", squeezed!(include_bytes!("../../std/rc.rs"))),
    ("result", squeezed!(include_bytes!("../../std/result.rs"))),
    ("slice", squeezed!(include_bytes!("../../std/slice.rs"))),
    ("str", squeezed!(include_bytes!("../../std/str.rs"))),
    ("string", squeezed!(include_bytes!("../../std/string.rs"))),
    ("sync", squeezed!(include_bytes!("../../std/sync.rs"))),
    ("thread", squeezed!(include_bytes!("../../std/thread.rs"))),
    ("time", squeezed!(include_bytes!("../../std/time.rs"))),
    ("vec", squeezed!(include_bytes!("../../std/vec.rs"))),
];

/// `std::clone`: compiler-bound (the host build has core's). Clone of a
/// Copy type, a tuple or array of Clone, or a `#[derive(Clone)]` ADT is
/// compiler-known (`rs.clone.N`); other types need an `impl Clone`.
pub static CLONE: &[u8] = b"
pub trait Clone {
    fn clone(&self) -> Self;
}
";

/// `std::default`: compiler-bound. Default of the scalars (zero, false,
/// '\0'), `()`, `&str` (""), Option (None), tuples and arrays of Default,
/// and a `#[derive(Default)]` ADT is compiler-known (`rs.default.N`).
pub static DEFAULT: &[u8] = b"
pub trait Default {
    fn default() -> Self;
}
";

/// `std::convert`: compiler-bound. Into is From's (the blanket impl);
/// From is reflexive, and compiler-known for the lossless scalar
/// conversions (`u32: From<u8>`, `f64: From<i32>`, `u32: From<char>`, ..):
/// `rs.from.N`, a cast. G70's AsRef and AsMut (core's, with the
/// forwarding impls for references; std-lite has the impls for its
/// types); G85's Infallible, TryFrom and TryInto with core's blanket
/// impls (std-lite has the integer and char ones).
const CONVERT_SRC: &[u8] = b"
pub trait From<T> {
    fn from(value: T) -> Self;
}
pub trait Into<T> {
    fn into(self) -> T;
}
impl<T, U: From<T>> Into<U> for T {
    fn into(self) -> U {
        U::from(self)
    }
}
impl<T> From<T> for T {
    fn from(t: T) -> T {
        t
    }
}
pub trait AsRef<T: ?Sized> {
    fn as_ref(&self) -> &T;
}
pub trait AsMut<T: ?Sized> {
    fn as_mut(&mut self) -> &mut T;
}
impl<T: ?Sized + AsRef<U>, U: ?Sized> AsRef<U> for &T {
    fn as_ref(&self) -> &U {
        <T as AsRef<U>>::as_ref(*self)
    }
}
impl<T: ?Sized + AsRef<U>, U: ?Sized> AsRef<U> for &mut T {
    fn as_ref(&self) -> &U {
        <T as AsRef<U>>::as_ref(*self)
    }
}
impl<T: ?Sized + AsMut<U>, U: ?Sized> AsMut<U> for &mut T {
    fn as_mut(&mut self) -> &mut U {
        <T as AsMut<U>>::as_mut(*self)
    }
}
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Infallible {}
pub trait TryFrom<T>: Sized {
    type Error;
    fn try_from(value: T) -> Result<Self, Self::Error>;
}
pub trait TryInto<T>: Sized {
    type Error;
    fn try_into(self) -> Result<T, Self::Error>;
}
impl<T, U: TryFrom<T>> TryInto<U> for T {
    type Error = U::Error;
    fn try_into(self) -> Result<U, U::Error> {
        U::try_from(self)
    }
}
impl<T, U: Into<T>> TryFrom<U> for T {
    type Error = Infallible;
    fn try_from(value: U) -> Result<T, Infallible> {
        Ok(U::into(value))
    }
}
";

pub static CONVERT: &[u8] = squeezed!(CONVERT_SRC);

/// `std::cmp`: compiler-bound, in core's shape (`Rhs = Self`). `==` on
/// scalars and `&str` is built in; on other types it is `PartialEq::eq`,
/// compiler-known for tuples, arrays, slices and `#[derive(PartialEq)]`
/// ADTs (`rs.eq.N`). Floats are PartialEq but not Eq. PartialOrd and Ord
/// likewise (`rs.pcmp.N`, `rs.cmp.N`): lexicographic for tuples, arrays,
/// slices, `str` and structs; an enum by discriminant, then fields.
const CMP_SRC: &[u8] = b"
pub trait PartialEq<Rhs: ?Sized = Self> {
    fn eq(&self, other: &Rhs) -> bool;
    fn ne(&self, other: &Rhs) -> bool {
        !self.eq(other)
    }
}
pub trait Eq: PartialEq {}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Ordering {
    Less = -1,
    Equal = 0,
    Greater = 1,
}

impl Ordering {
    pub fn is_eq(self) -> bool {
        matches!(self, Ordering::Equal)
    }
    pub fn is_ne(self) -> bool {
        !matches!(self, Ordering::Equal)
    }
    pub fn is_lt(self) -> bool {
        matches!(self, Ordering::Less)
    }
    pub fn is_gt(self) -> bool {
        matches!(self, Ordering::Greater)
    }
    pub fn is_le(self) -> bool {
        !matches!(self, Ordering::Greater)
    }
    pub fn is_ge(self) -> bool {
        !matches!(self, Ordering::Less)
    }
    pub fn reverse(self) -> Ordering {
        match self {
            Ordering::Less => Ordering::Greater,
            Ordering::Equal => Ordering::Equal,
            Ordering::Greater => Ordering::Less,
        }
    }
    pub fn then(self, other: Ordering) -> Ordering {
        match self { Ordering::Equal => other, _ => self }
    }
    pub fn then_with<F: FnOnce() -> Ordering>(self, f: F) -> Ordering {
        match self { Ordering::Equal => f(), _ => self }
    }
}

pub trait PartialOrd<Rhs: ?Sized = Self>: PartialEq<Rhs> {
    fn partial_cmp(&self, other: &Rhs) -> Option<Ordering>;
    fn lt(&self, other: &Rhs) -> bool {
        matches!(self.partial_cmp(other), Some(Ordering::Less))
    }
    fn le(&self, other: &Rhs) -> bool {
        matches!(self.partial_cmp(other), Some(Ordering::Less | Ordering::Equal))
    }
    fn gt(&self, other: &Rhs) -> bool {
        matches!(self.partial_cmp(other), Some(Ordering::Greater))
    }
    fn ge(&self, other: &Rhs) -> bool {
        matches!(self.partial_cmp(other), Some(Ordering::Greater | Ordering::Equal))
    }
}

pub trait Ord: Eq + PartialOrd {
    fn cmp(&self, other: &Self) -> Ordering;
    fn max(self, other: Self) -> Self {
        match self.cmp(&other) { Ordering::Greater => self, _ => other }
    }
    fn min(self, other: Self) -> Self {
        match self.cmp(&other) { Ordering::Greater => other, _ => self }
    }
    fn clamp(self, min: Self, max: Self) -> Self {
        assert!(min <= max);
        if self < min {
            min
        } else if self > max {
            max
        } else {
            self
        }
    }
}

pub fn max<T: Ord>(v1: T, v2: T) -> T {
    v1.max(v2)
}

pub fn min<T: Ord>(v1: T, v2: T) -> T {
    v1.min(v2)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Reverse<T>(pub T);

impl<T: PartialOrd> PartialOrd for Reverse<T> {
    fn partial_cmp(&self, other: &Reverse<T>) -> Option<Ordering> {
        other.0.partial_cmp(&self.0)
    }
    fn lt(&self, other: &Reverse<T>) -> bool {
        other.0 < self.0
    }
    fn le(&self, other: &Reverse<T>) -> bool {
        other.0 <= self.0
    }
    fn gt(&self, other: &Reverse<T>) -> bool {
        other.0 > self.0
    }
    fn ge(&self, other: &Reverse<T>) -> bool {
        other.0 >= self.0
    }
}

impl<T: Ord> Ord for Reverse<T> {
    fn cmp(&self, other: &Reverse<T>) -> Ordering {
        other.0.cmp(&self.0)
    }
}
";

/// `std::cmp`, as embedded (squeezed).
pub static CMP: &[u8] = squeezed!(CMP_SRC);

/// `std::ops`: compiler-bound (with the compiler's `Drop`). `*x` and
/// autoderef of a type with a Deref impl call `deref` (`deref_mut` where
/// the place is used mutably); `x[i]` of a type with an Index impl calls
/// `index` (`index_mut`). References, raw pointers, arrays and slices are
/// built in; Box's deref is its pointer's. The operator traits (Add, Sub,
/// Mul, Div, Rem, Neg, Not and the *Assign ones), in core's shapes; each
/// one's method is its only item (called by path or method syntax until
/// typeck dispatches the operators to them). The Fn traits (M6) are
/// compiler-known: closures, fn items, fn pointers and `&F`/`&mut F`
/// implement them (`Sema::fn_kind`), users can't (E0183), and a call
/// `f(a, b)` goes through `rs.call.K.N`, their untupled `call*`.
const OPS_SRC: &[u8] = b"
pub use super::iter::Range;
pub trait Deref {
    type Target: ?Sized;
    fn deref(&self) -> &Self::Target;
}
pub trait DerefMut: Deref {
    fn deref_mut(&mut self) -> &mut Self::Target;
}
pub trait Index<Idx: ?Sized> {
    type Output: ?Sized;
    #[track_caller]
    fn index(&self, index: Idx) -> &Self::Output;
}
pub trait IndexMut<Idx: ?Sized>: Index<Idx> {
    #[track_caller]
    fn index_mut(&mut self, index: Idx) -> &mut Self::Output;
}
pub trait Add<Rhs = Self> {
    type Output;
    fn add(self, rhs: Rhs) -> Self::Output;
}
pub trait Sub<Rhs = Self> {
    type Output;
    fn sub(self, rhs: Rhs) -> Self::Output;
}
pub trait Mul<Rhs = Self> {
    type Output;
    fn mul(self, rhs: Rhs) -> Self::Output;
}
pub trait Div<Rhs = Self> {
    type Output;
    fn div(self, rhs: Rhs) -> Self::Output;
}
pub trait Rem<Rhs = Self> {
    type Output;
    fn rem(self, rhs: Rhs) -> Self::Output;
}
pub trait Neg {
    type Output;
    fn neg(self) -> Self::Output;
}
pub trait Not {
    type Output;
    fn not(self) -> Self::Output;
}
pub trait AddAssign<Rhs = Self> {
    fn add_assign(&mut self, rhs: Rhs);
}
pub trait SubAssign<Rhs = Self> {
    fn sub_assign(&mut self, rhs: Rhs);
}
pub trait MulAssign<Rhs = Self> {
    fn mul_assign(&mut self, rhs: Rhs);
}
pub trait DivAssign<Rhs = Self> {
    fn div_assign(&mut self, rhs: Rhs);
}
pub trait RemAssign<Rhs = Self> {
    fn rem_assign(&mut self, rhs: Rhs);
}
pub trait BitXor<Rhs = Self> {
    type Output;
    fn bitxor(self, rhs: Rhs) -> Self::Output;
}
pub trait BitAnd<Rhs = Self> {
    type Output;
    fn bitand(self, rhs: Rhs) -> Self::Output;
}
pub trait BitOr<Rhs = Self> {
    type Output;
    fn bitor(self, rhs: Rhs) -> Self::Output;
}
pub trait Shl<Rhs = Self> {
    type Output;
    fn shl(self, rhs: Rhs) -> Self::Output;
}
pub trait Shr<Rhs = Self> {
    type Output;
    fn shr(self, rhs: Rhs) -> Self::Output;
}
pub trait BitXorAssign<Rhs = Self> {
    fn bitxor_assign(&mut self, rhs: Rhs);
}
pub trait BitAndAssign<Rhs = Self> {
    fn bitand_assign(&mut self, rhs: Rhs);
}
pub trait BitOrAssign<Rhs = Self> {
    fn bitor_assign(&mut self, rhs: Rhs);
}
pub trait ShlAssign<Rhs = Self> {
    fn shl_assign(&mut self, rhs: Rhs);
}
pub trait ShrAssign<Rhs = Self> {
    fn shr_assign(&mut self, rhs: Rhs);
}
pub trait FnOnce<Args> {
    type Output;
}
pub trait FnMut<Args>: FnOnce<Args> {}
pub trait Fn<Args>: FnMut<Args> {}
";

pub static OPS: &[u8] = squeezed!(OPS_SRC);

/// The compiler-bound modules parsed as std source after STD_FILES (host
/// only, as STD_FILES).
#[cfg(feature = "board")]
pub static COMPILER_MODS: &[(&str, &[u8])] = &[];
#[cfg(not(feature = "board"))]
pub static COMPILER_MODS: &[(&str, &[u8])] = &[("intrinsics", INTRINSICS), ("clone", CLONE), ("cmp", CMP), ("default", DEFAULT), ("convert", CONVERT), ("ops", OPS), ("rt", RT)];

/// `std::rt`: `write!`'s sink over a `fmt::Write` (contract 3.5.3, into
/// an io::Write through its FmtAdapter): rsrt.h's rs_write_fn, `k` being
/// `(this fn, &mut W)`; 1 for fmt::Error.
pub static RT: &[u8] = b"
pub unsafe fn sink_write<W: super::fmt::Write>(k: *mut (*const u8, *mut W), p: *const u8, n: usize) -> i32 {
    match (*(*k).1).write_str(super::intrinsics::str_from_utf8_unchecked(super::intrinsics::slice_from_raw_parts(p, n))) {
        Ok(()) => 0,
        Err(_) => 1,
    }
}
";

/// `std::intrinsics` (rsc/std/README.md's table, agreed with H): the
/// signatures only. The builder lowers each call in place (FnSrc::Intrinsic);
/// the bodies are never checked.
pub static INTRINSICS: &[u8] = b"
use super::fmt::Debug;
pub fn size_of<T>() -> usize { loop {} }
pub fn align_of<T>() -> usize { loop {} }
pub fn forget<T>(v: T) { loop {} }
pub unsafe fn ptr_read<T>(p: *const T) -> T { loop {} }
pub unsafe fn ptr_write<T>(p: *mut T, v: T) { loop {} }
pub unsafe fn ptr_add<T>(p: *mut T, n: usize) -> *mut T { loop {} }
pub unsafe fn slice_from_raw_parts<'a, T>(p: *const T, len: usize) -> &'a [T] { loop {} }
pub unsafe fn slice_from_raw_parts_mut<'a, T>(p: *mut T, len: usize) -> &'a mut [T] { loop {} }
pub unsafe fn str_from_utf8_unchecked(b: &[u8]) -> &str { loop {} }
pub unsafe fn char_from_u32_unchecked(c: u32) -> char { loop {} }
pub unsafe fn rs_alloc(size: usize, align: usize) -> *mut u8 { loop {} }
pub unsafe fn rs_realloc(p: *mut u8, old_size: usize, align: usize, new_size: usize) -> *mut u8 { loop {} }
pub unsafe fn rs_dealloc(p: *mut u8, size: usize, align: usize) { loop {} }
pub fn panic_str(msg: &str) -> ! { loop {} }
pub fn panic_bounds(index: usize, len: usize) -> ! { loop {} }
pub fn panic_unwrap_none() -> ! { loop {} }
pub fn panic_unwrap_err<E: Debug>(e: &E) -> ! { loop {} }
pub fn panic_unwrap_err_ok<T: Debug>(t: &T) -> ! { loop {} }
pub fn panic_expect_err<E: Debug>(msg: &str, e: &E) -> ! { loop {} }
pub unsafe fn rs_read(fd: i32, p: *mut u8, n: usize) -> i32 { loop {} }
pub unsafe fn rs_write_fd(fd: i32, p: *const u8, n: usize) -> i32 { loop {} }
pub unsafe fn rs_open(path: *const u8, len: usize, mode: u32) -> i32 { loop {} }
pub fn rs_close(fd: i32) -> i32 { loop {} }
pub unsafe fn rs_unlink(path: *const u8, len: usize) -> i32 { loop {} }
pub unsafe fn rs_stdin_fill(len: *mut usize) -> *const u8 { loop {} }
pub fn rs_stdin_consume(n: usize) { loop {} }
pub unsafe fn rs_stdout_write(p: *const u8, n: usize) -> i32 { loop {} }
pub fn rs_stdout_try_flush() -> i32 { loop {} }
pub unsafe fn rs_stderr_write(p: *const u8, n: usize) -> i32 { loop {} }
pub fn rs_args_len() -> usize { loop {} }
pub unsafe fn rs_arg(i: usize, len: *mut usize) -> *const u8 { loop {} }
pub unsafe fn rs_strerror(code: i32, len: *mut usize) -> *const u8 { loop {} }
pub unsafe fn rs_getenv(name: *const u8, len: usize, out: *mut *const u8) -> isize { loop {} }
pub unsafe fn rs_setenv(k: *const u8, klen: usize, v: *const u8, vlen: usize) -> i32 { loop {} }
pub unsafe fn rs_unsetenv(k: *const u8, klen: usize) -> i32 { loop {} }
pub unsafe fn rs_mkdir(path: *const u8, len: usize, mode: u32) -> i32 { loop {} }
pub unsafe fn rs_rmdir(path: *const u8, len: usize) -> i32 { loop {} }
pub unsafe fn rs_opendir(path: *const u8, len: usize) -> i32 { loop {} }
pub unsafe fn rs_getdents(fd: i32, buf: *mut u8, cap: usize) -> i32 { loop {} }
pub unsafe fn rs_readlink(path: *const u8, len: usize, buf: *mut u8, cap: usize) -> i32 { loop {} }
pub fn rs_fcntl(fd: i32, cmd: i32, arg: i32) -> i32 { loop {} }
pub unsafe fn rs_thread_spawn(f: fn(*mut u8), arg: *mut u8, stack: usize, name: *const u8, nlen: usize, h: *mut u32) -> i32 { loop {} }
pub fn rs_thread_join(h: u32) -> i32 { loop {} }
pub fn rs_thread_drop(h: u32) { loop {} }
pub unsafe fn rs_futex_wait(a: *const u32, expect: u32, timeout_ns: u64) -> u32 { loop {} }
pub unsafe fn rs_futex_wake(a: *const u32, n: u32) { loop {} }
pub unsafe fn rs_atomic_cas(p: *mut u32, old: u32, new: u32) -> u32 { loop {} }
pub unsafe fn rs_atomic_rmw(p: *mut u32, op: u32, v: u32) -> u32 { loop {} }
pub unsafe fn rs_atomic_load(p: *const u32) -> u32 { loop {} }
pub unsafe fn rs_atomic_store(p: *mut u32, v: u32) { loop {} }
pub unsafe fn rs_atomic_cas8(p: *mut u8, old: u32, new: u32) -> u32 { loop {} }
pub unsafe fn rs_atomic_rmw8(p: *mut u8, op: u32, v: u32) -> u32 { loop {} }
pub unsafe fn rs_atomic_load8(p: *const u8) -> u32 { loop {} }
pub unsafe fn rs_atomic_store8(p: *mut u8, v: u32) { loop {} }
pub fn rs_sleep(secs: u64, nanos: u32) { loop {} }
pub fn rs_yield() { loop {} }
pub fn is_copy<T>() -> bool { loop {} }
pub fn needs_drop<T>() -> bool { loop {} }
pub fn size_of_val<T: ?Sized>(v: &T) -> usize { loop {} }
pub fn align_of_val<T: ?Sized>(v: &T) -> usize { loop {} }
";

/// The intrinsics from `Intr::Read` on (contract 3.5.2): each a call of
/// the runtime function of the same name, in `Intr` order.
pub static SYS_NAMES: [&str; 37] = [
    "rs_read", "rs_write_fd", "rs_open", "rs_close", "rs_unlink", "rs_stdin_fill", "rs_stdin_consume", "rs_stdout_write", "rs_stdout_try_flush", "rs_stderr_write", "rs_args_len", "rs_arg", "rs_strerror", "rs_getenv",
    "rs_setenv", "rs_unsetenv", "rs_mkdir", "rs_rmdir", "rs_opendir", "rs_getdents", "rs_readlink", "rs_fcntl",
    // G244: threads (contract 3.5.7)
    "rs_thread_spawn", "rs_thread_join", "rs_thread_drop", "rs_futex_wait", "rs_futex_wake", "rs_atomic_cas", "rs_atomic_rmw", "rs_atomic_load", "rs_atomic_store", "rs_atomic_cas8", "rs_atomic_rmw8", "rs_atomic_load8", "rs_atomic_store8", "rs_sleep", "rs_yield",
];

/// The intrinsics, by name (`intr_of`); std.rmeta has each by its index
/// in `INTRS`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Intr {
    SizeOf,
    AlignOf,
    Forget,
    PtrRead,
    PtrWrite,
    PtrAdd,
    SliceFromRawParts,
    SliceFromRawPartsMut,
    StrFromUtf8Unchecked,
    CharFromU32Unchecked,
    Alloc,
    Realloc,
    Dealloc,
    PanicStr,
    PanicBounds,
    PanicUnwrapNone,
    PanicUnwrapErr,
    PanicUnwrapErrOk,
    PanicExpectErr,
    Read,
    WriteFd,
    Open,
    Close,
    Unlink,
    StdinFill,
    StdinConsume,
    StdoutWrite,
    StdoutTryFlush,
    StderrWrite,
    ArgsLen,
    Arg,
    Strerror,
    Getenv,
    Setenv,
    Unsetenv,
    Mkdir,
    Rmdir,
    Opendir,
    Getdents,
    Readlink,
    Fcntl,
    ThreadSpawn,
    ThreadJoin,
    ThreadDrop,
    FutexWait,
    FutexWake,
    AtomicCas,
    AtomicRmw,
    AtomicLoad,
    AtomicStore,
    AtomicCas8,
    AtomicRmw8,
    AtomicLoad8,
    AtomicStore8,
    Sleep,
    Yield,
    // (not runtime calls: after the SYS_NAMES run)
    IsCopy,
    NeedsDrop,
    SizeOfVal,
    AlignOfVal,
}

/// Every `Intr`, at its discriminant.
pub static INTRS: [Intr; 60] = {
    use Intr::*;
    [
        SizeOf, AlignOf, Forget, PtrRead, PtrWrite, PtrAdd, SliceFromRawParts, SliceFromRawPartsMut, StrFromUtf8Unchecked, CharFromU32Unchecked, Alloc, Realloc, Dealloc, PanicStr, PanicBounds, PanicUnwrapNone, PanicUnwrapErr, PanicUnwrapErrOk, PanicExpectErr, Read, WriteFd, Open, Close, Unlink, StdinFill,
        StdinConsume, StdoutWrite, StdoutTryFlush, StderrWrite, ArgsLen, Arg, Strerror, Getenv, Setenv, Unsetenv, Mkdir, Rmdir, Opendir, Getdents, Readlink, Fcntl, ThreadSpawn, ThreadJoin, ThreadDrop, FutexWait, FutexWake, AtomicCas, AtomicRmw, AtomicLoad, AtomicStore, AtomicCas8, AtomicRmw8, AtomicLoad8, AtomicStore8, Sleep, Yield, IsCopy, NeedsDrop, SizeOfVal, AlignOfVal,
    ]
};

#[cfg(not(feature = "board"))]
pub fn intr_of(name: &[u8]) -> Option<Intr> {
    Some(match name {
        b"size_of" => Intr::SizeOf,
        b"align_of" => Intr::AlignOf,
        b"is_copy" => Intr::IsCopy,
        b"needs_drop" => Intr::NeedsDrop,
        b"size_of_val" => Intr::SizeOfVal,
        b"align_of_val" => Intr::AlignOfVal,
        b"forget" => Intr::Forget,
        b"ptr_read" => Intr::PtrRead,
        b"ptr_write" => Intr::PtrWrite,
        b"ptr_add" => Intr::PtrAdd,
        b"slice_from_raw_parts" => Intr::SliceFromRawParts,
        b"slice_from_raw_parts_mut" => Intr::SliceFromRawPartsMut,
        b"str_from_utf8_unchecked" => Intr::StrFromUtf8Unchecked,
        b"char_from_u32_unchecked" => Intr::CharFromU32Unchecked,
        b"rs_alloc" => Intr::Alloc,
        b"rs_realloc" => Intr::Realloc,
        b"rs_dealloc" => Intr::Dealloc,
        b"panic_str" => Intr::PanicStr,
        b"panic_bounds" => Intr::PanicBounds,
        b"panic_unwrap_none" => Intr::PanicUnwrapNone,
        b"panic_unwrap_err" => Intr::PanicUnwrapErr,
        b"panic_unwrap_err_ok" => Intr::PanicUnwrapErrOk,
        b"panic_expect_err" => Intr::PanicExpectErr,
        _ => return SYS_NAMES.iter().position(|s| s.as_bytes() == name).map(|i| INTRS[Intr::Read as usize + i]),
    })
}
