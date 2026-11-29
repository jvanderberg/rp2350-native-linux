//! std-lite's source (`rsc/std/*.rs`, workstream H), embedded: each
//! `NAME.rs` is the module `std::NAME` (docs/rsc-m5-sema.md section 3).
//! `std/host/` is the host build's and is not embedded. A file added to
//! `rsc/std/` goes in this list too (a unit test checks).

/// (module name, source), in a fixed order: their FileIds follow it.
pub static STD_FILES: &[(&str, &[u8])] = &[
    ("boxed", include_bytes!("../../std/boxed.rs")),
    ("mem", include_bytes!("../../std/mem.rs")),
    ("option", include_bytes!("../../std/option.rs")),
    ("prelude", include_bytes!("../../std/prelude.rs")),
    ("result", include_bytes!("../../std/result.rs")),
    ("slice", include_bytes!("../../std/slice.rs")),
    ("str", include_bytes!("../../std/str.rs")),
    ("string", include_bytes!("../../std/string.rs")),
    ("vec", include_bytes!("../../std/vec.rs")),
];

/// `std::clone`: compiler-bound (the host build has core's). Clone of a
/// Copy type, a tuple or array of Clone, or a `#[derive(Clone)]` ADT is
/// compiler-known (`rs.clone.N`); other types need an `impl Clone`.
pub static CLONE: &[u8] = b"
pub trait Clone {
    fn clone(&self) -> Self;
}
";

/// `std::cmp`: compiler-bound, in core's shape (`Rhs = Self`). `==` on
/// scalars and `&str` is built in; on other types it is `PartialEq::eq`,
/// compiler-known for tuples, arrays, slices and `#[derive(PartialEq)]`
/// ADTs (`rs.eq.N`). Floats are PartialEq but not Eq. PartialOrd and Ord
/// likewise (`rs.pcmp.N`, `rs.cmp.N`): lexicographic for tuples, arrays,
/// slices, `str` and structs; an enum by discriminant, then fields.
pub static CMP: &[u8] = b"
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
        match self { Ordering::Equal => true, _ => false }
    }
    pub fn is_ne(self) -> bool {
        match self { Ordering::Equal => false, _ => true }
    }
    pub fn is_lt(self) -> bool {
        match self { Ordering::Less => true, _ => false }
    }
    pub fn is_gt(self) -> bool {
        match self { Ordering::Greater => true, _ => false }
    }
    pub fn is_le(self) -> bool {
        match self { Ordering::Greater => false, _ => true }
    }
    pub fn is_ge(self) -> bool {
        match self { Ordering::Less => false, _ => true }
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
}

pub trait PartialOrd<Rhs: ?Sized = Self>: PartialEq<Rhs> {
    fn partial_cmp(&self, other: &Rhs) -> Option<Ordering>;
    fn lt(&self, other: &Rhs) -> bool {
        match self.partial_cmp(other) { Some(Ordering::Less) => true, _ => false }
    }
    fn le(&self, other: &Rhs) -> bool {
        match self.partial_cmp(other) { Some(Ordering::Less) | Some(Ordering::Equal) => true, _ => false }
    }
    fn gt(&self, other: &Rhs) -> bool {
        match self.partial_cmp(other) { Some(Ordering::Greater) => true, _ => false }
    }
    fn ge(&self, other: &Rhs) -> bool {
        match self.partial_cmp(other) { Some(Ordering::Greater) | Some(Ordering::Equal) => true, _ => false }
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
";

/// The compiler-bound modules parsed as std source after STD_FILES.
pub static COMPILER_MODS: &[(&str, &[u8])] = &[("intrinsics", INTRINSICS), ("clone", CLONE), ("cmp", CMP)];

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
";

/// The intrinsics, by name.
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
}

pub fn intr_of(name: &[u8]) -> Option<Intr> {
    Some(match name {
        b"size_of" => Intr::SizeOf,
        b"align_of" => Intr::AlignOf,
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
        _ => return None,
    })
}
