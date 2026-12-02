//! `std::hash`: Hash and Hasher in core's shapes, core's impls for the
//! std-lite types (each writes what core's does, in the same calls, so a
//! user's Hasher sees the same stream), and DefaultHasher: FNV-1a, 64-bit,
//! with its fixed offset basis (not SipHash: hashes, and so HashMap's
//! order, differ from rustc's).
//!
//! No `Hash for [T; N]`: rsc has no const generics (G3); `&a[..]` hashes
//! as rustc hashes the array. `#[derive(Hash)]` is the compiler's.

use super::boxed::Box;
use super::cmp::{Ordering, Reverse};
use super::intrinsics::{size_of, slice_from_raw_parts};
use super::iter::{Bound, Range, RangeFrom, RangeFull, RangeInclusive, RangeTo, RangeToInclusive};
use super::option::Option::{self, None, Some};
use super::result::Result::{self, Err, Ok};
use super::string::String;
use super::vec::Vec;

pub trait Hasher {
    fn finish(&self) -> u64;
    fn write(&mut self, bytes: &[u8]);

    fn write_u8(&mut self, i: u8) {
        self.write(&[i])
    }
    fn write_u16(&mut self, i: u16) {
        self.write(&[i as u8, (i >> 8) as u8])
    }
    fn write_u32(&mut self, i: u32) {
        self.write(&[i as u8, (i >> 8) as u8, (i >> 16) as u8, (i >> 24) as u8])
    }
    fn write_u64(&mut self, i: u64) {
        self.write(&[i as u8, (i >> 8) as u8, (i >> 16) as u8, (i >> 24) as u8, (i >> 32) as u8, (i >> 40) as u8, (i >> 48) as u8, (i >> 56) as u8])
    }
    /// Its native-endian bytes (4 on the board).
    fn write_usize(&mut self, i: usize) {
        if size_of::<usize>() == 4 {
            self.write_u32(i as u32)
        } else {
            self.write_u64(i as u64)
        }
    }
    fn write_i8(&mut self, i: i8) {
        self.write_u8(i as u8)
    }
    fn write_i16(&mut self, i: i16) {
        self.write_u16(i as u16)
    }
    fn write_i32(&mut self, i: i32) {
        self.write_u32(i as u32)
    }
    fn write_i64(&mut self, i: i64) {
        self.write_u64(i as u64)
    }
    fn write_isize(&mut self, i: isize) {
        self.write_usize(i as usize)
    }
    /// core's (unstable) default: a slice's length.
    fn write_length_prefix(&mut self, len: usize) {
        self.write_usize(len)
    }
    /// core's (unstable) default: the bytes, then 0xff.
    fn write_str(&mut self, s: &str) {
        self.write(s.as_bytes());
        self.write_u8(0xff);
    }
}

/// Each method forwards (core's).
impl<H: Hasher + ?Sized> Hasher for &mut H {
    fn finish(&self) -> u64 {
        (**self).finish()
    }
    fn write(&mut self, bytes: &[u8]) {
        (**self).write(bytes)
    }
    fn write_u8(&mut self, i: u8) {
        (**self).write_u8(i)
    }
    fn write_u16(&mut self, i: u16) {
        (**self).write_u16(i)
    }
    fn write_u32(&mut self, i: u32) {
        (**self).write_u32(i)
    }
    fn write_u64(&mut self, i: u64) {
        (**self).write_u64(i)
    }
    fn write_usize(&mut self, i: usize) {
        (**self).write_usize(i)
    }
    fn write_i8(&mut self, i: i8) {
        (**self).write_i8(i)
    }
    fn write_i16(&mut self, i: i16) {
        (**self).write_i16(i)
    }
    fn write_i32(&mut self, i: i32) {
        (**self).write_i32(i)
    }
    fn write_i64(&mut self, i: i64) {
        (**self).write_i64(i)
    }
    fn write_isize(&mut self, i: isize) {
        (**self).write_isize(i)
    }
    fn write_length_prefix(&mut self, len: usize) {
        (**self).write_length_prefix(len)
    }
    fn write_str(&mut self, s: &str) {
        (**self).write_str(s)
    }
}

pub trait Hash {
    fn hash<H: Hasher>(&self, state: &mut H);

    /// Each in order (core's default; the integers write the slice's bytes
    /// at once).
    fn hash_slice<H: Hasher>(data: &[Self], state: &mut H)
    where
        Self: Sized,
    {
        let mut i = 0;
        while i < data.len() {
            data[i].hash(state);
            i += 1;
        }
    }
}

/// The bytes of `data` (native-endian) in one write: the integers'
/// hash_slice (core's).
fn write_bytes_of<T, H: Hasher>(data: &[T], state: &mut H) {
    if data.len() == 0 {
        let e: [u8; 0] = [];
        state.write(&e);
    } else {
        state.write(unsafe { slice_from_raw_parts(&data[0] as *const T as *const u8, data.len() * size_of::<T>()) })
    }
}

impl Hash for u8 {
    fn hash<H: Hasher>(&self, state: &mut H) {
        state.write_u8(*self)
    }
    fn hash_slice<H: Hasher>(data: &[u8], state: &mut H) {
        state.write(data)
    }
}

impl Hash for u16 {
    fn hash<H: Hasher>(&self, state: &mut H) {
        state.write_u16(*self)
    }
    fn hash_slice<H: Hasher>(data: &[u16], state: &mut H) {
        write_bytes_of(data, state)
    }
}

impl Hash for u32 {
    fn hash<H: Hasher>(&self, state: &mut H) {
        state.write_u32(*self)
    }
    fn hash_slice<H: Hasher>(data: &[u32], state: &mut H) {
        write_bytes_of(data, state)
    }
}

impl Hash for u64 {
    fn hash<H: Hasher>(&self, state: &mut H) {
        state.write_u64(*self)
    }
    fn hash_slice<H: Hasher>(data: &[u64], state: &mut H) {
        write_bytes_of(data, state)
    }
}

impl Hash for usize {
    fn hash<H: Hasher>(&self, state: &mut H) {
        state.write_usize(*self)
    }
    fn hash_slice<H: Hasher>(data: &[usize], state: &mut H) {
        write_bytes_of(data, state)
    }
}

impl Hash for i8 {
    fn hash<H: Hasher>(&self, state: &mut H) {
        state.write_i8(*self)
    }
    fn hash_slice<H: Hasher>(data: &[i8], state: &mut H) {
        write_bytes_of(data, state)
    }
}

impl Hash for i16 {
    fn hash<H: Hasher>(&self, state: &mut H) {
        state.write_i16(*self)
    }
    fn hash_slice<H: Hasher>(data: &[i16], state: &mut H) {
        write_bytes_of(data, state)
    }
}

impl Hash for i32 {
    fn hash<H: Hasher>(&self, state: &mut H) {
        state.write_i32(*self)
    }
    fn hash_slice<H: Hasher>(data: &[i32], state: &mut H) {
        write_bytes_of(data, state)
    }
}

impl Hash for i64 {
    fn hash<H: Hasher>(&self, state: &mut H) {
        state.write_i64(*self)
    }
    fn hash_slice<H: Hasher>(data: &[i64], state: &mut H) {
        write_bytes_of(data, state)
    }
}

impl Hash for isize {
    fn hash<H: Hasher>(&self, state: &mut H) {
        state.write_isize(*self)
    }
    fn hash_slice<H: Hasher>(data: &[isize], state: &mut H) {
        write_bytes_of(data, state)
    }
}

impl Hash for bool {
    fn hash<H: Hasher>(&self, state: &mut H) {
        state.write_u8(*self as u8)
    }
}

impl Hash for char {
    fn hash<H: Hasher>(&self, state: &mut H) {
        state.write_u32(*self as u32)
    }
}

impl Hash for str {
    fn hash<H: Hasher>(&self, state: &mut H) {
        state.write_str(self)
    }
}

impl Hash for String {
    fn hash<H: Hasher>(&self, state: &mut H) {
        state.write_str(self.as_str())
    }
}

impl<T: Hash + ?Sized> Hash for &T {
    fn hash<H: Hasher>(&self, state: &mut H) {
        (**self).hash(state)
    }
}

impl<T: Hash + ?Sized> Hash for &mut T {
    fn hash<H: Hasher>(&self, state: &mut H) {
        (**self).hash(state)
    }
}

impl Hash for () {
    fn hash<H: Hasher>(&self, _state: &mut H) {}
}

impl<A: Hash> Hash for (A,) {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.hash(state);
    }
}

impl<A: Hash, B: Hash> Hash for (A, B) {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.hash(state);
        self.1.hash(state);
    }
}

impl<A: Hash, B: Hash, C: Hash> Hash for (A, B, C) {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.hash(state);
        self.1.hash(state);
        self.2.hash(state);
    }
}

impl<A: Hash, B: Hash, C: Hash, D: Hash> Hash for (A, B, C, D) {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.hash(state);
        self.1.hash(state);
        self.2.hash(state);
        self.3.hash(state);
    }
}

/// The length, then the elements (core's).
impl<T: Hash> Hash for [T] {
    fn hash<H: Hasher>(&self, state: &mut H) {
        state.write_length_prefix(self.len());
        Hash::hash_slice(self, state)
    }
}

/// G159: core's, as the slice (its length, then the elements).
impl<T: Hash, const N: usize> Hash for [T; N] {
    fn hash<H: Hasher>(&self, state: &mut H) {
        let s: &[T] = self;
        Hash::hash(s, state)
    }
}

impl<T: Hash> Hash for Vec<T> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        Hash::hash(self.as_slice(), state)
    }
}

impl<T: Hash> Hash for Box<T> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        (**self).hash(state)
    }
}

/// G62: as core's derive(Hash): the one field.
impl<T: Hash> Hash for Reverse<T> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.hash(state)
    }
}

/// As derive(Hash): the discriminant as an isize, then the fields.
impl<T: Hash> Hash for Option<T> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        match self {
            None => state.write_isize(0),
            Some(x) => {
                state.write_isize(1);
                x.hash(state);
            }
        }
    }
}

impl<T: Hash, E: Hash> Hash for Result<T, E> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        match self {
            Ok(x) => {
                state.write_isize(0);
                x.hash(state);
            }
            Err(e) => {
                state.write_isize(1);
                e.hash(state);
            }
        }
    }
}

/// core's derive, with Ordering's `repr(i8)` discriminant.
impl Hash for Ordering {
    fn hash<H: Hasher>(&self, state: &mut H) {
        state.write_i8(match self {
            Ordering::Less => -1,
            Ordering::Equal => 0,
            Ordering::Greater => 1,
        })
    }
}

impl<Idx: Hash> Hash for Range<Idx> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.start.hash(state);
        self.end.hash(state);
    }
}

/// As its derive would: start, end, exhausted.
impl<Idx: Hash> Hash for RangeInclusive<Idx> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.start.hash(state);
        self.end.hash(state);
        self.exhausted.hash(state);
    }
}

/// G63's, as their derives: the fields in order (RangeFull none).
impl<Idx: Hash> Hash for RangeFrom<Idx> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.start.hash(state);
    }
}

impl<Idx: Hash> Hash for RangeTo<Idx> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.end.hash(state);
    }
}

impl<Idx: Hash> Hash for RangeToInclusive<Idx> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.end.hash(state);
    }
}

impl Hash for RangeFull {
    fn hash<H: Hasher>(&self, state: &mut H) {
        let _ = state;
    }
}

/// As derive(Hash): the discriminant as an isize, then the field.
impl<T: Hash> Hash for Bound<T> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        match self {
            Bound::Included(x) => {
                state.write_isize(0);
                x.hash(state);
            }
            Bound::Excluded(x) => {
                state.write_isize(1);
                x.hash(state);
            }
            Bound::Unbounded => state.write_isize(2),
        }
    }
}

// ---- DefaultHasher: FNV-1a 64 ----

/// `a + b` mod 2^64, in 32-bit halves (no `wrapping_add` in rsc yet: G4).
fn wadd(a: u64, b: u64) -> u64 {
    let lo = (a & 0xffff_ffff) + (b & 0xffff_ffff);
    let hi = (a >> 32) + (b >> 32) + (lo >> 32);
    ((hi & 0xffff_ffff) << 32) | (lo & 0xffff_ffff)
}

/// `h * 0x100000001b3` (FNV's 64-bit prime, 2^40 + 0x1b3) mod 2^64.
fn fnv_mul(h: u64) -> u64 {
    wadd(h << 40, wadd((h & 0xffff_ffff) * 0x1b3, ((h >> 32) * 0x1b3) << 32))
}

/// FNV-1a, 64-bit, from the fixed offset basis: the same hash on every
/// run (rustc's RandomState is seeded per process).
#[derive(Clone, Debug)]
pub struct DefaultHasher {
    h: u64,
}

impl DefaultHasher {
    pub fn new() -> DefaultHasher {
        DefaultHasher { h: 0xcbf2_9ce4_8422_2325 }
    }
}

impl super::default::Default for DefaultHasher {
    fn default() -> DefaultHasher {
        DefaultHasher::new()
    }
}

impl Hasher for DefaultHasher {
    fn finish(&self) -> u64 {
        self.h
    }
    fn write(&mut self, bytes: &[u8]) {
        let mut h = self.h;
        let mut i = 0;
        while i < bytes.len() {
            h = fnv_mul(h ^ bytes[i] as u64);
            i += 1;
        }
        self.h = h;
    }
}

/// `x`'s DefaultHasher hash (HashMap's).
pub(crate) fn hash_of<T: Hash + ?Sized>(x: &T) -> u64 {
    let mut s = DefaultHasher::new();
    x.hash(&mut s);
    s.finish()
}
