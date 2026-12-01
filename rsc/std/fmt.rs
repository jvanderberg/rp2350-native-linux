//! `std::fmt`'s source part: the `Write` trait and String's impl. These
//! items join the compiler-built std::fmt (Formatter, Error, Result,
//! Display, Debug), so `Result` here is `fmt::Result`. rsc-only: the host
//! build's fmt is core's (and host/impls.rs has String's Write there).
//! No `write_fmt`: rsc has no `fmt::Arguments` to give it a signature;
//! `write!` / `writeln!` are compiler-known and never call it.

use super::default::Default;
use super::intrinsics::{align_of, rs_alloc, slice_from_raw_parts, slice_from_raw_parts_mut, str_from_utf8_unchecked};
use super::result::Result::Ok;
use super::string::{encode_utf8, String};

pub trait Write {
    fn write_str(&mut self, s: &str) -> Result;

    /// core's default: `c`'s UTF-8 through `write_str`.
    fn write_char(&mut self, c: char) -> Result {
        let mut b = [0u8; 4];
        let n = encode_utf8(c as u32, &mut b);
        self.write_str(unsafe { str_from_utf8_unchecked(&b[..n]) })
    }
}

impl Write for String {
    fn write_str(&mut self, s: &str) -> Result {
        self.push_str(s);
        Ok(())
    }

    fn write_char(&mut self, c: char) -> Result {
        self.push(c);
        Ok(())
    }
}

// ---- rsc-only impls of core traits ----
//
// core's own impls that rsc's compiler-built trait modules don't have.
// They are here because fmt.rs is the one std file the host build doesn't
// compile (there, core has them; host/impls.rs is the reverse).

/// `&[]` and `&mut []`, as core's.
impl<'a, T> Default for &'a [T] {
    // rsc gaps: `-> Self` here is E0106 (Self's lifetime read as
    // elided), and `&[]` isn't promoted to 'static (E0515); so the empty
    // slice is made from Vec::new's dangling pointer.
    fn default() -> &'a [T] {
        unsafe { slice_from_raw_parts(rs_alloc(0, align_of::<T>()) as *const T, 0) }
    }
}

impl<'a, T> Default for &'a mut [T] {
    fn default() -> &'a mut [T] {
        unsafe { slice_from_raw_parts_mut(rs_alloc(0, align_of::<T>()) as *mut T, 0) }
    }
}

/// `{:<}`, `{:>}`, `{:^}`: [`Formatter::align`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Alignment {
    Left,
    Right,
    Center,
}

// Formatter's spec accessors (G81): the fields of its `spec`, rsrt.h's
// rs_spec (+0 fill, +4 width, +8 precision, +12 flags, +13 align)
impl Formatter {
    fn flag(&self, b: u8) -> bool {
        unsafe { *self.spec.add(12) & b != 0 }
    }
    fn word(&self, k: usize) -> u32 {
        unsafe { *(self.spec as *const u32).add(k) }
    }
    pub fn width(&self) -> Option<usize> {
        if self.flag(0x40) { Some(self.word(1) as usize) } else { None }
    }
    pub fn precision(&self) -> Option<usize> {
        if self.flag(0x80) { Some(self.word(2) as usize) } else { None }
    }
    pub fn fill(&self) -> char {
        unsafe { *(self.spec as *const char) }
    }
    pub fn align(&self) -> Option<Alignment> {
        match unsafe { *self.spec.add(13) } {
            1 => Some(Alignment::Left),
            2 => Some(Alignment::Right),
            3 => Some(Alignment::Center),
            _ => None,
        }
    }
    pub fn sign_plus(&self) -> bool {
        self.flag(1)
    }
    pub fn sign_minus(&self) -> bool {
        self.flag(2)
    }
    pub fn alternate(&self) -> bool {
        self.flag(4)
    }
    pub fn sign_aware_zero_pad(&self) -> bool {
        self.flag(8)
    }
}

// ---- the Debug builders (core 1.97's fmt::builders) ----
//
// debug_struct, debug_tuple, debug_list, debug_set and debug_map, `{:#?}`
// through core's PadAdapter: a Formatter over a sink that indents after
// each newline, keeping the outer spec (so `{:#x?}` stays hex inside).
// The sink is rsrt.h's (write fn, &mut W) pair, as `write!` builds for a
// fmt::Write. core's `&dyn Debug` arguments are `&T` here (the same
// calls); the `_with` forms (unstable) are left out.

use super::iter::IntoIterator;

/// core's PadAdapter: four spaces after each newline.
struct PadAdapter {
    fmt: *mut Formatter,
    on_newline: bool,
}

impl Write for PadAdapter {
    fn write_str(&mut self, s: &str) -> Result {
        let f = unsafe { &mut *self.fmt };
        let b = s.as_bytes();
        let mut i = 0;
        // each piece through a newline (core's split_inclusive('\n'))
        while i < b.len() {
            let mut j = i;
            while j < b.len() && b[j] != b'\n' {
                j += 1;
            }
            if j < b.len() {
                j += 1;
            }
            if self.on_newline {
                f.write_str("    ")?;
            }
            self.on_newline = b[j - 1] == b'\n';
            f.write_str(unsafe { str_from_utf8_unchecked(&b[i..j]) })?;
            i = j;
        }
        Ok(())
    }
}

/// rsrt.h's rs_write_fn, as `rt::sink_write` is for a PadAdapter.
type PadSinkFn = unsafe fn(*mut (*const u8, *mut PadAdapter), *const u8, usize) -> i32;

/// `body` on a Formatter writing through a PadAdapter around `f` (core's
/// `wrap_buf`), with f's spec; `on_newline` carried in and out.
fn padded<F: FnOnce(&mut Formatter) -> Result>(f: &mut Formatter, on_newline: &mut bool, body: F) -> Result {
    let mut pad = PadAdapter { fmt: f as *mut Formatter, on_newline: *on_newline };
    let wf: PadSinkFn = super::rt::sink_write::<PadAdapter>;
    // (rsc has no fn-pointer to raw-pointer cast: the pointer's bits)
    let wp: *const u8 = unsafe { *(&wf as *const PadSinkFn as *const *const u8) };
    let mut sink: (*const u8, *mut PadAdapter) = (wp, &mut pad as *mut PadAdapter);
    let mut inner = Formatter { out: &mut sink as *mut (*const u8, *mut PadAdapter) as *mut u8, spec: f.spec };
    let r = body(&mut inner);
    *on_newline = pad.on_newline;
    r
}

/// `..` and the closer, for finish_non_exhaustive with fields.
fn non_exhaustive(f: &mut Formatter, close: &str, plain: &str) -> Result {
    if f.alternate() {
        let mut nl = true;
        padded(f, &mut nl, |w: &mut Formatter| w.write_str("..\n"))?;
        f.write_str(close)
    } else {
        f.write_str(plain)
    }
}

/// `Formatter::debug_struct`'s.
pub struct DebugStruct<'a> {
    fmt: &'a mut Formatter,
    result: Result,
    has_fields: bool,
}

/// `Formatter::debug_tuple`'s.
pub struct DebugTuple<'a> {
    fmt: &'a mut Formatter,
    result: Result,
    fields: usize,
    empty_name: bool,
}

/// `Formatter::debug_list`'s and `debug_set`'s (core's DebugInner).
pub struct DebugList<'a> {
    fmt: &'a mut Formatter,
    result: Result,
    has_fields: bool,
}

pub struct DebugSet<'a> {
    inner: DebugList<'a>,
}

/// `Formatter::debug_map`'s: `on_newline` is core's PadAdapterState,
/// carried from a key to its value.
pub struct DebugMap<'a> {
    fmt: &'a mut Formatter,
    result: Result,
    has_fields: bool,
    has_key: bool,
    on_newline: bool,
}

impl Formatter {
    pub fn debug_struct<'b>(&'b mut self, name: &str) -> DebugStruct<'b> {
        let result = self.write_str(name);
        DebugStruct { fmt: self, result, has_fields: false }
    }

    pub fn debug_tuple<'b>(&'b mut self, name: &str) -> DebugTuple<'b> {
        let result = self.write_str(name);
        DebugTuple { fmt: self, result, fields: 0, empty_name: name.is_empty() }
    }

    pub fn debug_list<'b>(&'b mut self) -> DebugList<'b> {
        let result = self.write_str("[");
        DebugList { fmt: self, result, has_fields: false }
    }

    pub fn debug_set<'b>(&'b mut self) -> DebugSet<'b> {
        let result = self.write_str("{");
        DebugSet { inner: DebugList { fmt: self, result, has_fields: false } }
    }

    pub fn debug_map<'b>(&'b mut self) -> DebugMap<'b> {
        let result = self.write_str("{");
        DebugMap { fmt: self, result, has_fields: false, has_key: false, on_newline: true }
    }
}

fn struct_field<T: Debug + ?Sized>(f: &mut Formatter, has_fields: bool, name: &str, value: &T) -> Result {
    if f.alternate() {
        if !has_fields {
            f.write_str(" {\n")?;
        }
        let mut nl = true;
        padded(f, &mut nl, |w: &mut Formatter| {
            w.write_str(name)?;
            w.write_str(": ")?;
            Debug::fmt(value, w)?;
            w.write_str(",\n")
        })
    } else {
        f.write_str(if has_fields { ", " } else { " { " })?;
        f.write_str(name)?;
        f.write_str(": ")?;
        Debug::fmt(value, f)
    }
}

impl<'a> DebugStruct<'a> {
    pub fn field<T: Debug + ?Sized>(&mut self, name: &str, value: &T) -> &mut DebugStruct<'a> {
        if self.result.is_ok() {
            self.result = struct_field(self.fmt, self.has_fields, name, value);
        }
        self.has_fields = true;
        self
    }

    pub fn finish_non_exhaustive(&mut self) -> Result {
        if self.result.is_ok() {
            self.result = if self.has_fields { non_exhaustive(self.fmt, "}", ", .. }") } else { self.fmt.write_str(" { .. }") };
        }
        self.result
    }

    pub fn finish(&mut self) -> Result {
        if self.has_fields && self.result.is_ok() {
            self.result = if self.fmt.alternate() { self.fmt.write_str("}") } else { self.fmt.write_str(" }") };
        }
        self.result
    }
}

fn tuple_field<T: Debug + ?Sized>(f: &mut Formatter, fields: usize, value: &T) -> Result {
    if f.alternate() {
        if fields == 0 {
            f.write_str("(\n")?;
        }
        let mut nl = true;
        padded(f, &mut nl, |w: &mut Formatter| {
            Debug::fmt(value, w)?;
            w.write_str(",\n")
        })
    } else {
        f.write_str(if fields == 0 { "(" } else { ", " })?;
        Debug::fmt(value, f)
    }
}

impl<'a> DebugTuple<'a> {
    pub fn field<T: Debug + ?Sized>(&mut self, value: &T) -> &mut DebugTuple<'a> {
        if self.result.is_ok() {
            self.result = tuple_field(self.fmt, self.fields, value);
        }
        self.fields += 1;
        self
    }

    pub fn finish_non_exhaustive(&mut self) -> Result {
        if self.result.is_ok() {
            self.result = if self.fields > 0 { non_exhaustive(self.fmt, ")", ", ..)") } else { self.fmt.write_str("(..)") };
        }
        self.result
    }

    /// core's: a one-field tuple with no name gets its `,`.
    pub fn finish(&mut self) -> Result {
        if self.fields > 0 && self.result.is_ok() {
            if self.fields == 1 && self.empty_name && !self.fmt.alternate() {
                self.result = self.fmt.write_str(",");
            }
            if self.result.is_ok() {
                self.result = self.fmt.write_str(")");
            }
        }
        self.result
    }
}

fn list_entry<T: Debug + ?Sized>(f: &mut Formatter, has_fields: bool, value: &T) -> Result {
    if f.alternate() {
        if !has_fields {
            f.write_str("\n")?;
        }
        let mut nl = true;
        padded(f, &mut nl, |w: &mut Formatter| {
            Debug::fmt(value, w)?;
            w.write_str(",\n")
        })
    } else {
        if has_fields {
            f.write_str(", ")?;
        }
        Debug::fmt(value, f)
    }
}

impl<'a> DebugList<'a> {
    pub fn entry<T: Debug + ?Sized>(&mut self, value: &T) -> &mut DebugList<'a> {
        if self.result.is_ok() {
            self.result = list_entry(self.fmt, self.has_fields, value);
        }
        self.has_fields = true;
        self
    }

    pub fn entries<D: Debug, I: IntoIterator<Item = D>>(&mut self, entries: I) -> &mut DebugList<'a> {
        for e in entries {
            self.entry(&e);
        }
        self
    }

    /// (core's doesn't keep this result.)
    pub fn finish_non_exhaustive(&mut self) -> Result {
        if self.result.is_err() {
            return self.result;
        }
        if self.has_fields { non_exhaustive(self.fmt, "]", ", ..]") } else { self.fmt.write_str("..]") }
    }

    pub fn finish(&mut self) -> Result {
        if self.result.is_ok() {
            self.result = self.fmt.write_str("]");
        }
        self.result
    }
}

impl<'a> DebugSet<'a> {
    pub fn entry<T: Debug + ?Sized>(&mut self, value: &T) -> &mut DebugSet<'a> {
        self.inner.entry(value);
        self
    }

    pub fn entries<D: Debug, I: IntoIterator<Item = D>>(&mut self, entries: I) -> &mut DebugSet<'a> {
        for e in entries {
            self.inner.entry(&e);
        }
        self
    }

    pub fn finish_non_exhaustive(&mut self) -> Result {
        if self.inner.result.is_ok() {
            self.inner.result = if self.inner.has_fields { non_exhaustive(self.inner.fmt, "}", ", ..}") } else { self.inner.fmt.write_str("..}") };
        }
        self.inner.result
    }

    pub fn finish(&mut self) -> Result {
        if self.inner.result.is_ok() {
            self.inner.result = self.inner.fmt.write_str("}");
        }
        self.inner.result
    }
}

fn map_key<K: Debug + ?Sized>(f: &mut Formatter, has_fields: bool, on_newline: &mut bool, key: &K) -> Result {
    if f.alternate() {
        if !has_fields {
            f.write_str("\n")?;
        }
        *on_newline = true;
        padded(f, on_newline, |w: &mut Formatter| {
            Debug::fmt(key, w)?;
            w.write_str(": ")
        })
    } else {
        if has_fields {
            f.write_str(", ")?;
        }
        Debug::fmt(key, f)?;
        f.write_str(": ")
    }
}

fn map_value<V: Debug + ?Sized>(f: &mut Formatter, on_newline: &mut bool, value: &V) -> Result {
    if f.alternate() {
        padded(f, on_newline, |w: &mut Formatter| {
            Debug::fmt(value, w)?;
            w.write_str(",\n")
        })
    } else {
        Debug::fmt(value, f)
    }
}

impl<'a> DebugMap<'a> {
    pub fn entry<K: Debug + ?Sized, V: Debug + ?Sized>(&mut self, key: &K, value: &V) -> &mut DebugMap<'a> {
        self.key(key);
        self.value(value)
    }

    /// core's asserts (at std-lite's location).
    pub fn key<K: Debug + ?Sized>(&mut self, key: &K) -> &mut DebugMap<'a> {
        if self.result.is_ok() {
            if self.has_key {
                panic!("attempted to begin a new map entry without completing the previous one")
            }
            self.result = map_key(self.fmt, self.has_fields, &mut self.on_newline, key);
            if self.result.is_ok() {
                self.has_key = true;
            }
        }
        self
    }

    pub fn value<V: Debug + ?Sized>(&mut self, value: &V) -> &mut DebugMap<'a> {
        if self.result.is_ok() {
            if !self.has_key {
                panic!("attempted to format a map value before its key")
            }
            self.result = map_value(self.fmt, &mut self.on_newline, value);
            if self.result.is_ok() {
                self.has_key = false;
            }
        }
        self.has_fields = true;
        self
    }

    pub fn entries<K: Debug, V: Debug, I: IntoIterator<Item = (K, V)>>(&mut self, entries: I) -> &mut DebugMap<'a> {
        for (k, v) in entries {
            self.entry(&k, &v);
        }
        self
    }

    pub fn finish_non_exhaustive(&mut self) -> Result {
        if self.result.is_ok() {
            if self.has_key {
                panic!("attempted to finish a map with a partial entry")
            }
            self.result = if self.has_fields { non_exhaustive(self.fmt, "}", ", ..}") } else { self.fmt.write_str("..}") };
        }
        self.result
    }

    pub fn finish(&mut self) -> Result {
        if self.result.is_ok() {
            if self.has_key {
                panic!("attempted to finish a map with a partial entry")
            }
            self.result = self.fmt.write_str("}");
        }
        self.result
    }
}

/// core's: an Infallible can't exist. (Here, not in num.rs: the host
/// build's Infallible is core's, Display included.)
impl Display for super::convert::Infallible {
    fn fmt(&self, _f: &mut Formatter) -> Result {
        match *self {}
    }
}

/// G197 (G76 tier 2): core's array/equality.rs, the slice side:
/// `v[1..] == [2, 3]`, `&v[..2] == [1, 2]`. (`[T; N] == [U; N]` at T == U
/// is the compiler's; `&[T] == &[T; N]` is typeck's unsizing.) Here, not in
/// slice.rs: the host build's PartialEq is core's (E0117 there).
impl<T: super::cmp::PartialEq<U>, U, const N: usize> super::cmp::PartialEq<[U; N]> for [T] {
    fn eq(&self, other: &[U; N]) -> bool {
        super::slice::eq_by(self, other)
    }
}

impl<'a, T: super::cmp::PartialEq<U>, U, const N: usize> super::cmp::PartialEq<[U; N]> for &'a [T] {
    fn eq(&self, other: &[U; N]) -> bool {
        super::slice::eq_by(*self, other)
    }
}

/// G132: core's `impl<I: Iterator + ?Sized> Iterator for Box<I>`, for the
/// boxed dyn only (`Box<dyn Iterator<Item = T>>`): with rsc's method
/// probe, a generic `Box<I>` impl took `b.cmp(&c)` on a Box<i32> for
/// Iterator::cmp (G220). Here, not iter.rs: std-lite's Box is `T: Sized`
/// under rustc.
impl<'d, T> super::iter::Iterator for super::boxed::Box<dyn super::iter::Iterator<Item = T> + 'd> {
    type Item = T;
    fn next(&mut self) -> super::option::Option<T> {
        (**self).next()
    }
    fn size_hint(&self) -> (usize, super::option::Option<usize>) {
        (**self).size_hint()
    }
    fn nth(&mut self, n: usize) -> super::option::Option<T> {
        (**self).nth(n)
    }
    fn try_fold<B, F: FnMut(B, T) -> R, R: super::iter::RscTry<B>>(&mut self, init: B, f: F) -> R {
        super::iter::__RscSpecOf::__rsc_try_fold_of(&mut **self, init, f)
    }
    fn __rsc_advance_by(&mut self, n: usize) -> usize {
        (**self).__rsc_advance_by(n)
    }
}
