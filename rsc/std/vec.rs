//! `Vec<T>`. The layout is `{ptr, cap, len}` (rsrt.h's rs_string, which
//! String and `format!` rely on). An empty Vec has a dangling, aligned,
//! non-null `ptr` and `cap` 0; a Vec of a zero-sized type has `cap`
//! `usize::MAX` and never allocates. Growth matches alloc's RawVec, so
//! `capacity()` prints the same as under rustc.

use super::intrinsics::{align_of, panic_bounds, ptr_add, ptr_read, ptr_write, rs_alloc, rs_dealloc, rs_realloc, size_of};
use super::intrinsics::{slice_from_raw_parts, slice_from_raw_parts_mut};
use super::mem::drop;
use super::option::Option::{self, None, Some};
use super::clone::Clone;
use super::cmp::{Eq, PartialEq};
use super::ops::{Deref, DerefMut, Index, IndexMut};
use super::default::Default;
use super::intrinsics::{forget, is_copy, needs_drop};
use super::fmt;
use super::iter::{slice_range, DoubleEndedIterator, ExactSizeIterator, Extend, FromIterator, IntoIterator, Iterator, RangeBounds};
use super::slice::{byte_add, end_of, eq_by, items_between, Iter, IterMut, SliceExt, SliceIndex};

pub struct Vec<T> {
    pub(crate) ptr: *mut T,
    pub(crate) cap: usize,
    pub(crate) len: usize,
}

/// std's: a Vec owns its elements (its raw pointer isn't Send itself).
unsafe impl<T: Send> Send for Vec<T> {}
unsafe impl<T: Sync> Sync for Vec<T> {}

fn capacity_overflow() -> ! {
    panic!("capacity overflow")
}

/// Vec's buffer arithmetic with T's size and align as arguments, so every
/// Vec<T> shares one copy instead of one per T (btree-mono). The new
/// buffer of exactly `cap` elements (cap > 0, size > 0).
fn raw_set_cap(ptr: *mut u8, old_cap: usize, cap: usize, size: usize, align: usize) -> *mut u8 {
    if cap > (isize::MAX as usize - (align - 1)) / size {
        capacity_overflow();
    }
    unsafe {
        if old_cap == 0 {
            rs_alloc(cap * size, align)
        } else {
            rs_realloc(ptr, old_cap * size, align, cap * size)
        }
    }
}

/// RawVec::grow_amortized's new capacity, for elements of `size` bytes.
fn raw_grow_cap(len: usize, old_cap: usize, additional: usize, size: usize) -> usize {
    if size == 0 || additional > usize::MAX - len {
        capacity_overflow();
    }
    let need = len + additional;
    let mut cap = old_cap * 2;
    if cap < need {
        cap = need;
    }
    let min = if size == 1 { 8 } else if size <= 1024 { 4 } else { 1 };
    if cap < min {
        cap = min;
    }
    cap
}

/// `[T; N]`'s by-value IntoIterator (S's G3a: a `vec::IntoIter`): a Vec of
/// the `n` items at `p`, moved out (the caller doesn't drop the array).
#[doc(hidden)]
pub unsafe fn __from_array<T>(p: *const T, n: usize) -> Vec<T> {
    let mut v = Vec::with_capacity(n);
    for i in 0..n {
        unsafe { ptr_write(ptr_add(v.ptr, i), ptr_read(ptr_add(p as *mut T, i) as *const T)) };
    }
    v.len = n;
    v
}

impl<T> Vec<T> {
    pub fn new() -> Vec<T> {
        let cap = if size_of::<T>() == 0 { usize::MAX } else { 0 };
        let ptr = unsafe { rs_alloc(0, align_of::<T>()) } as *mut T;
        Vec { ptr, cap, len: 0 }
    }

    pub fn with_capacity(capacity: usize) -> Vec<T> {
        let mut v = Vec::new();
        if v.cap < capacity {
            v.set_cap(capacity);
        }
        v
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn capacity(&self) -> usize {
        self.cap
    }

    /// The new buffer, of exactly `cap` elements (cap > 0, T sized > 0).
    fn set_cap(&mut self, cap: usize) {
        self.ptr = raw_set_cap(self.ptr as *mut u8, self.cap, cap, size_of::<T>(), align_of::<T>()) as *mut T;
        self.cap = cap;
    }

    /// Room for `additional` more, amortized (RawVec::grow_amortized).
    fn grow(&mut self, additional: usize) {
        let cap = raw_grow_cap(self.len, self.cap, additional, size_of::<T>());
        self.set_cap(cap);
    }

    pub fn reserve(&mut self, additional: usize) {
        if self.cap - self.len < additional {
            self.grow(additional);
        }
    }

    /// G166: alloc's: the buffer cut to `len` when it's larger (freed at
    /// 0); a zero-sized T's capacity stays usize::MAX.
    pub fn shrink_to_fit(&mut self) {
        if self.cap > self.len {
            self.shrink(self.len);
        }
    }

    /// G166: alloc's: to `min_capacity`, but not below `len`.
    pub fn shrink_to(&mut self, min_capacity: usize) {
        if self.cap > min_capacity {
            self.shrink(if self.len > min_capacity { self.len } else { min_capacity });
        }
    }

    /// RawVec::shrink: exactly `cap` (< self.cap) elements.
    fn shrink(&mut self, cap: usize) {
        let (size, align) = (size_of::<T>(), align_of::<T>());
        if size == 0 {
            return;
        }
        unsafe {
            if cap == 0 {
                rs_dealloc(self.ptr as *mut u8, self.cap * size, align);
                self.ptr = rs_alloc(0, align) as *mut T;
            } else {
                self.ptr = rs_realloc(self.ptr as *mut u8, self.cap * size, align, cap * size) as *mut T;
            }
        }
        self.cap = cap;
    }

    /// G166: alloc's: the range's items, as `drain`'s; `replace_with`
    /// goes in their place when the Splice is dropped.
    pub fn splice<R: RangeBounds<usize>, I: IntoIterator<Item = T>>(&mut self, range: R, replace_with: I) -> Splice<'_, T, I::IntoIter> {
        Splice { drain: self.drain(range), replace_with: replace_with.into_iter() }
    }

    pub fn reserve_exact(&mut self, additional: usize) {
        if self.cap - self.len < additional {
            if size_of::<T>() == 0 || additional > usize::MAX - self.len {
                capacity_overflow();
            }
            self.set_cap(self.len + additional);
        }
    }

    fn at(&self, i: usize) -> *mut T {
        unsafe { ptr_add(self.ptr, i) }
    }

    pub fn push(&mut self, value: T) {
        if self.len == self.cap {
            self.grow(1);
        }
        unsafe { ptr_write(self.at(self.len), value) }
        self.len += 1;
    }

    pub fn pop(&mut self) -> Option<T> {
        if self.len == 0 {
            return None;
        }
        self.len -= 1;
        Some(unsafe { ptr_read(self.at(self.len) as *const T) })
    }

    /// Drops the elements from `len` on, first to last.
    pub fn truncate(&mut self, len: usize) {
        let old = self.len;
        if len >= old {
            return;
        }
        self.len = len;
        // (no loop for a T whose drop does nothing)
        if needs_drop::<T>() {
            for i in len..old {
                drop(unsafe { ptr_read(self.at(i) as *const T) });
            }
        }
    }

    pub fn clear(&mut self) {
        self.truncate(0);
    }

    /// rustc's: `f` on each element in order; one it rejects is dropped
    /// there and then, and the kept ones move down.
    pub fn retain<F: FnMut(&T) -> bool>(&mut self, f: F) {
        let mut f = f;
        let n = self.len;
        let mut gone = 0;
        for i in 0..n {
            let p = self.at(i);
            if !f(unsafe { &*p }) {
                drop(unsafe { ptr_read(p as *const T) });
                gone += 1;
            } else if gone > 0 {
                unsafe { ptr_write(self.at(i - gone), ptr_read(p as *const T)) }
            }
        }
        self.len = n - gone;
    }

    /// G51: retain's with `&mut T` (rustc's; std's since 1.61).
    pub fn retain_mut<F: FnMut(&mut T) -> bool>(&mut self, f: F) {
        let mut f = f;
        let n = self.len;
        let mut gone = 0;
        for i in 0..n {
            let p = self.at(i);
            if !f(unsafe { &mut *p }) {
                drop(unsafe { ptr_read(p as *const T) });
                gone += 1;
            } else if gone > 0 {
                unsafe { ptr_write(self.at(i - gone), ptr_read(p as *const T)) }
            }
        }
        self.len = n - gone;
    }

    /// G66: rustc's: `same_bucket(this, the last kept)` for each element
    /// after the first, in order; a repeat is dropped there and then.
    pub fn dedup_by<F: FnMut(&mut T, &mut T) -> bool>(&mut self, mut same_bucket: F) {
        let len = self.len;
        if len <= 1 {
            return;
        }
        let mut w = 1;
        for r in 1..len {
            if same_bucket(unsafe { &mut *self.at(r) }, unsafe { &mut *self.at(w - 1) }) {
                drop(unsafe { ptr_read(self.at(r) as *const T) });
            } else {
                if r != w {
                    unsafe { ptr_write(self.at(w), ptr_read(self.at(r) as *const T)) }
                }
                w += 1;
            }
        }
        self.len = w;
    }

    /// `key(this) == key(the last kept)`, this one's key first (rustc's).
    pub fn dedup_by_key<K: PartialEq, F: FnMut(&mut T) -> K>(&mut self, mut key: F) {
        self.dedup_by(|a: &mut T, b: &mut T| key(a) == key(b))
    }

    /// G71: alloc's: the items in `range` (core's `slice::range` and its
    /// panics), the Vec cut to the start meanwhile; the Drain's drop
    /// drops the ones not taken and moves the tail back.
    #[track_caller]
    pub fn drain<R: RangeBounds<usize>>(&mut self, range: R) -> Drain<'_, T> {
        let len = self.len;
        let r = slice_range(&range, len);
        self.len = r.start;
        Drain { idx: r.start, end: r.end, tail_start: r.end, tail_len: len - r.end, vec: self }
    }

    #[track_caller]
    pub fn insert(&mut self, index: usize, element: T) {
        let len = self.len;
        if index > len {
            panic!("insertion index (is {}) should be <= len (is {})", index, len);
        }
        if len == self.cap {
            self.grow(1);
        }
        let mut i = len;
        while i > index {
            unsafe { ptr_write(self.at(i), ptr_read(self.at(i - 1) as *const T)) }
            i -= 1;
        }
        unsafe { ptr_write(self.at(index), element) }
        self.len = len + 1;
    }

    #[track_caller]
    pub fn remove(&mut self, index: usize) -> T {
        let len = self.len;
        if index >= len {
            panic!("removal index (is {}) should be < len (is {})", index, len);
        }
        let v = unsafe { ptr_read(self.at(index) as *const T) };
        for i in index + 1..len {
            unsafe { ptr_write(self.at(i - 1), ptr_read(self.at(i) as *const T)) }
        }
        self.len = len - 1;
        v
    }

    /// The last element moves into `index`. (std's panic location is
    /// inside alloc, not the caller's.)
    pub fn swap_remove(&mut self, index: usize) -> T {
        let len = self.len;
        if index >= len {
            panic!("swap_remove index (is {}) should be < len (is {})", index, len);
        }
        let v = unsafe { ptr_read(self.at(index) as *const T) };
        if index != len - 1 {
            unsafe { ptr_write(self.at(index), ptr_read(self.at(len - 1) as *const T)) }
        }
        self.len = len - 1;
        v
    }

    #[track_caller]
    pub fn split_off(&mut self, at: usize) -> Vec<T> {
        let len = self.len;
        if at > len {
            panic!("`at` split index (is {}) should be <= len (is {})", at, len);
        }
        let mut other = Vec::with_capacity(len - at);
        for i in at..len {
            unsafe { ptr_write(other.at(i - at), ptr_read(self.at(i) as *const T)) }
        }
        other.len = len - at;
        self.len = at;
        other
    }

    /// G60: by an index or a range (core's, through `[T]`).
    pub fn get<I: SliceIndex<[T]>>(&self, index: I) -> Option<&I::Output> {
        index.get(self.as_slice())
    }

    pub fn get_mut<I: SliceIndex<[T]>>(&mut self, index: I) -> Option<&mut I::Output> {
        index.get_mut(self.as_mut_slice())
    }

    pub fn first(&self) -> Option<&T> {
        self.get(0)
    }

    pub fn last(&self) -> Option<&T> {
        if self.len == 0 { None } else { self.get(self.len - 1) }
    }

    /// Deref to `[T]`.
    pub fn as_slice(&self) -> &[T] {
        unsafe { slice_from_raw_parts(self.ptr as *const T, self.len) }
    }

    /// DerefMut to `[T]`.
    pub fn as_mut_slice(&mut self) -> &mut [T] {
        unsafe { slice_from_raw_parts_mut(self.ptr, self.len) }
    }

    pub fn as_ptr(&self) -> *const T {
        self.ptr as *const T
    }

    pub fn as_mut_ptr(&mut self) -> *mut T {
        self.ptr
    }

    /// G170: std's; the caller has initialized the first `new_len`.
    pub unsafe fn set_len(&mut self, new_len: usize) {
        self.len = new_len;
    }
}

impl<T> Deref for Vec<T> {
    type Target = [T];
    fn deref(&self) -> &[T] {
        self.as_slice()
    }
}

impl<T> DerefMut for Vec<T> {
    fn deref_mut(&mut self) -> &mut [T] {
        self.as_mut_slice()
    }
}

impl<T> Index<usize> for Vec<T> {
    type Output = T;
    /// Panics at the caller's `[` past the end.
    #[track_caller]
    fn index(&self, index: usize) -> &T {
        if index >= self.len {
            panic_bounds(index, self.len);
        }
        unsafe { &*self.at(index) }
    }
}

impl<T> IndexMut<usize> for Vec<T> {
    #[track_caller]
    fn index_mut(&mut self, index: usize) -> &mut T {
        if index >= self.len {
            panic_bounds(index, self.len);
        }
        unsafe { &mut *self.at(index) }
    }
}

impl<T> Vec<T> {
    /// Moves every element of `other` to the end, in order; `other` is
    /// left empty (its capacity kept).
    pub fn append(&mut self, other: &mut Vec<T>) {
        let n = other.len;
        self.reserve(n);
        for i in 0..n {
            unsafe { ptr_write(self.at(self.len + i), ptr_read(other.at(i) as *const T)) }
        }
        other.len = 0;
        self.len += n;
    }
}

impl<T: Clone> Vec<T> {
    /// Grows with clones of `value`, then `value` itself last (as
    /// rustc's); or truncates, `value` dropped after the elements.
    pub fn resize(&mut self, new_len: usize, value: T) {
        let len = self.len;
        if new_len > len {
            let n = new_len - len;
            self.reserve(n);
            for _ in 1..n {
                self.push(value.clone());
            }
            self.push(value);
        } else {
            self.truncate(new_len);
        }
    }
}

impl<T: PartialEq> Vec<T> {
    /// Removes consecutive repeats: each element is compared (`==`) with
    /// the last one kept, a repeat dropped at once (rustc's order).
    pub fn dedup(&mut self) {
        self.dedup_by(|a: &mut T, b: &mut T| *a == *b)
    }
}

impl<T: Copy> Vec<T> {
    /// (std's bound is Clone; rsc has Copy first.)
    pub fn extend_from_slice(&mut self, other: &[T]) {
        let n = other.len();
        self.reserve(n);
        for i in 0..n {
            unsafe { ptr_write(self.at(self.len + i), other[i]) }
        }
        self.len += n;
    }
}

impl<T> Drop for Vec<T> {
    fn drop(&mut self) {
        self.truncate(0);
        unsafe { rs_dealloc(self.ptr as *mut u8, self.cap * size_of::<T>(), align_of::<T>()) }
    }
}

impl<T> Default for Vec<T> {
    fn default() -> Vec<T> {
        Vec::new()
    }
}

impl<T: Clone> Clone for Vec<T> {
    /// Each element cloned in order, into a Vec of capacity `len` (std's
    /// `<[T]>::to_vec`).
    fn clone(&self) -> Vec<T> {
        let mut v = Vec::with_capacity(self.len);
        let mut i = 0;
        while i < self.len {
            let x = unsafe { &*self.at(i) };
            v.push(x.clone());
            i += 1;
        }
        v
    }
}

impl<T: PartialEq> PartialEq for Vec<T> {
    /// Lengths first, then element by element (the slices').
    fn eq(&self, other: &Vec<T>) -> bool {
        self.as_slice() == other.as_slice()
    }
}

impl<T: Eq> Eq for Vec<T> {}

// G76 (G3): alloc's vec/partial_eq.rs (`__impl_slice_eq1`), tier 1:
// `v == [..]`, `assert_eq!(v, &[..])`, element by element through
// `eq_by`, `T: PartialEq<U>` (`Vec<String> == ["a"]`).
impl<T: PartialEq<U>, U, const N: usize> PartialEq<[U; N]> for Vec<T> {
    fn eq(&self, other: &[U; N]) -> bool {
        eq_by(self.as_slice(), other)
    }
}

impl<'a, T: PartialEq<U>, U, const N: usize> PartialEq<&'a [U; N]> for Vec<T> {
    fn eq(&self, other: &&'a [U; N]) -> bool {
        eq_by(self.as_slice(), *other)
    }
}

// G197 (G76 tier 2): `v == &s[..]`, `&s[..] == v` (typeck's side is S's
// G76-S)
impl<'a, T: PartialEq<U>, U> PartialEq<&'a [U]> for Vec<T> {
    fn eq(&self, other: &&'a [U]) -> bool {
        eq_by(self.as_slice(), *other)
    }
}

impl<'a, T: PartialEq<U>, U> PartialEq<Vec<U>> for &'a [T] {
    fn eq(&self, other: &Vec<U>) -> bool {
        eq_by(*self, other.as_slice())
    }
}

/// `Vec<T>`'s owning iterator: the buffer, and the items not yet taken as
/// a (ptr, end) pair, as slice::Iter's (for a zero-sized T, `end` counts
/// them in bytes). Dropping it drops those, front to back, then frees the
/// buffer.
pub struct IntoIter<T> {
    buf: *mut T,
    cap: usize,
    ptr: *mut T,
    end: *mut T,
}

impl<T> IntoIter<T> {
    /// The elements not yet taken.
    pub fn as_slice(&self) -> &[T] {
        unsafe { slice_from_raw_parts(self.ptr as *const T, items_between(self.ptr, self.end)) }
    }

    pub fn as_mut_slice(&mut self) -> &mut [T] {
        unsafe { slice_from_raw_parts_mut(self.ptr, items_between(self.ptr, self.end)) }
    }
}

/// G123: whether T is Copy, core's `NonDrop` (vec::IntoIter is then
/// TrustedRandomAccessNoCoerce): G125's is_copy, folded at mono.
fn copy_items<T>() -> bool {
    is_copy::<T>()
}

impl<T> Iterator for IntoIter<T> {
    type Item = T;
    /// TrustedLen; TrustedRandomAccessNoCoerce when T is Copy (core's
    /// NonDrop), never TrustedRandomAccess proper (alloc's).
    fn __rsc_spec() -> u8 {
        if copy_items::<T>() { 3 } else { 1 }
    }
    /// G206: alloc's in_place_collectible (one item per item) for a
    /// NonDrop T.
    fn __rsc_in_place<U>() -> bool {
        copy_items::<T>()
            && size_of::<T>() != 0
            && size_of::<U>() != 0
            && align_of::<T>() == align_of::<U>()
            && size_of::<T>() >= size_of::<U>()
    }
    fn next(&mut self) -> Option<T> {
        let r = self.ptr;
        if r == self.end {
            return None;
        }
        if size_of::<T>() == 0 {
            self.end = byte_add(self.end, usize::MAX);
        } else {
            self.ptr = unsafe { ptr_add(r, 1) };
        }
        Some(unsafe { ptr_read(r as *const T) })
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        let n = items_between(self.ptr, self.end);
        (n, Some(n))
    }
}

impl<T> DoubleEndedIterator for IntoIter<T> {
    fn next_back(&mut self) -> Option<T> {
        if self.ptr == self.end {
            return None;
        }
        if size_of::<T>() == 0 {
            self.end = byte_add(self.end, usize::MAX);
            return Some(unsafe { ptr_read(self.ptr as *const T) });
        }
        self.end = unsafe { ptr_add(self.end, usize::MAX) };
        Some(unsafe { ptr_read(self.end as *const T) })
    }
}

impl<T> ExactSizeIterator for IntoIter<T> {}

impl<T> Drop for IntoIter<T> {
    fn drop(&mut self) {
        if needs_drop::<T>() {
            while let Some(x) = self.next() {
                drop(x);
            }
        }
        unsafe { rs_dealloc(self.buf as *mut u8, self.cap * size_of::<T>(), align_of::<T>()) }
    }
}

/// `Vec::drain`'s: the items `idx..end` of the buffer not yet taken, and
/// the tail to move back to the Vec's length on drop.
pub struct Drain<'a, T> {
    vec: &'a mut Vec<T>,
    idx: usize,
    end: usize,
    tail_start: usize,
    tail_len: usize,
}

impl<'a, T> Drain<'a, T> {
    /// The items not yet taken.
    pub fn as_slice(&self) -> &[T] {
        unsafe { slice_from_raw_parts(self.vec.at(self.idx) as *const T, self.end - self.idx) }
    }
}

impl<'a, T> Iterator for Drain<'a, T> {
    type Item = T;
    fn __rsc_spec() -> u8 {
        1
    }
    fn next(&mut self) -> Option<T> {
        if self.idx == self.end {
            return None;
        }
        self.idx += 1;
        Some(unsafe { ptr_read(self.vec.at(self.idx - 1) as *const T) })
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        let n = self.end - self.idx;
        (n, Some(n))
    }
}

impl<'a, T> DoubleEndedIterator for Drain<'a, T> {
    fn next_back(&mut self) -> Option<T> {
        if self.idx == self.end {
            return None;
        }
        self.end -= 1;
        Some(unsafe { ptr_read(self.vec.at(self.end) as *const T) })
    }
}

impl<'a, T> ExactSizeIterator for Drain<'a, T> {}

/// alloc's: the items not taken dropped front to back, then the tail
/// moved down to the Vec's length.
impl<'a, T> Drop for Drain<'a, T> {
    fn drop(&mut self) {
        while let Some(x) = self.next() {
            drop(x);
        }
        let start = self.vec.len;
        if self.tail_start != start {
            for i in 0..self.tail_len {
                unsafe { ptr_write(self.vec.at(start + i), ptr_read(self.vec.at(self.tail_start + i) as *const T)) }
            }
        }
        self.vec.len = start + self.tail_len;
    }
}

impl<'a, T> Drain<'a, T> {
    /// alloc's Drain::fill: the gap before the tail from `it`; false when
    /// it runs out first.
    fn fill<I: Iterator<Item = T>>(&mut self, it: &mut I) -> bool {
        while self.vec.len < self.tail_start {
            match it.next() {
                Some(x) => {
                    unsafe { ptr_write(self.vec.at(self.vec.len), x) }
                    self.vec.len += 1;
                }
                None => return false,
            }
        }
        true
    }

    /// alloc's Drain::move_tail: room for `additional` more before the
    /// tail (RawVec::reserve over the tail's end), the tail moved up.
    fn move_tail(&mut self, additional: usize) {
        let used = self.tail_start + self.tail_len;
        if self.vec.cap - used < additional {
            let cap = raw_grow_cap(used, self.vec.cap, additional, size_of::<T>());
            self.vec.set_cap(cap);
        }
        let mut i = self.tail_len;
        while i > 0 {
            i -= 1;
            unsafe { ptr_write(self.vec.at(self.tail_start + additional + i), ptr_read(self.vec.at(self.tail_start + i) as *const T)) }
        }
        self.tail_start += additional;
    }
}

/// G166: `Vec::splice`'s iterator (alloc's): the removed items, as a
/// Drain's; on drop, the rest of them dropped, then `replace_with` filled
/// in, by alloc's steps (the gap, then its size_hint's lower bound, then
/// the rest collected), so the capacities are alloc's.
/// (By T and I: rsc doesn't take a field's `I::Item` yet.)
pub struct Splice<'a, T, I: Iterator<Item = T>> {
    drain: Drain<'a, T>,
    replace_with: I,
}

impl<'a, T, I: Iterator<Item = T>> Iterator for Splice<'a, T, I> {
    type Item = T;
    fn next(&mut self) -> Option<T> {
        self.drain.next()
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.drain.size_hint()
    }
}

impl<'a, T, I: Iterator<Item = T>> Drop for Splice<'a, T, I> {
    fn drop(&mut self) {
        while let Some(x) = self.drain.next() {
            drop(x);
        }
        if self.drain.tail_len == 0 {
            Extend::extend(&mut *self.drain.vec, self.replace_with.by_ref());
            return;
        }
        if !self.drain.fill(&mut self.replace_with) {
            return;
        }
        let (lower, _) = self.replace_with.size_hint();
        if lower > 0 {
            self.drain.move_tail(lower);
            if !self.drain.fill(&mut self.replace_with) {
                return;
            }
        }
        let collected: Vec<T> = self.replace_with.by_ref().collect();
        let mut rest = collected.into_iter();
        let n = rest.len();
        if n > 0 {
            self.drain.move_tail(n);
            self.drain.fill(&mut rest);
        }
    }
}

/// `Drain([a, b])`, the items not yet taken (alloc's debug_tuple).
impl<'a, T: fmt::Debug> fmt::Debug for Drain<'a, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Drain(")?;
        fmt::Debug::fmt(self.as_slice(), f)?;
        f.write_str(")")
    }
}

impl<T> IntoIterator for Vec<T> {
    type Item = T;
    type IntoIter = IntoIter<T>;
    fn into_iter(self) -> IntoIter<T> {
        let it = IntoIter { buf: self.ptr, cap: self.cap, ptr: self.ptr, end: end_of(self.ptr, self.len) };
        forget(self);
        it
    }
}

impl<'a, T> IntoIterator for &'a Vec<T> {
    type Item = &'a T;
    type IntoIter = Iter<'a, T>;
    fn into_iter(self) -> Iter<'a, T> {
        SliceExt::iter(self.as_slice())
    }
}

impl<'a, T> IntoIterator for &'a mut Vec<T> {
    type Item = &'a mut T;
    type IntoIter = IterMut<'a, T>;
    fn into_iter(self) -> IterMut<'a, T> {
        SliceExt::iter_mut(self.as_mut_slice())
    }
}

impl<T> Vec<T> {
    /// RawVec's smallest non-zero capacity: 8, 4 or 1 by element size.
    fn min_non_zero_cap() -> usize {
        let size = size_of::<T>();
        if size == 1 { 8 } else if size <= 1024 { 4 } else { 1 }
    }

    /// alloc's extend_trusted: each item pushed, through for_each (so
    /// through fold, as alloc's; room is already made).
    fn extend_trusted<I: Iterator<Item = T>>(&mut self, iter: I) {
        iter.for_each(|x: T| self.push(x));
    }

    /// alloc's extend_desugared: a push of each item, with room for
    /// size_hint's lower bound plus one each time it's full.
    fn extend_desugared<I: Iterator<Item = T>>(&mut self, iter: I) {
        let mut it = iter;
        while let Some(x) = it.next() {
            if self.len == self.cap {
                let (lower, _) = it.size_hint();
                self.reserve(if lower == usize::MAX { lower } else { lower + 1 });
            }
            self.push(x);
        }
    }
}

/// alloc's capacities: a TrustedLen iterator's exact length; any other's
/// first item, then room for at least 4 (8 bytes, 1 over 1 KiB) or
/// size_hint's lower bound plus one. (rustc's in-place collect, which
/// keeps a `vec::IntoIter`'s buffer, isn't std-lite's.)
impl<T> FromIterator<T> for Vec<T> {
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Vec<T> {
        let mut it = iter.into_iter();
        if <I::IntoIter as Iterator>::__rsc_spec() & 1 != 0 {
            let n = match it.size_hint().1 {
                Some(n) => n,
                None => capacity_overflow(),
            };
            let mut v = Vec::with_capacity(n);
            v.extend_trusted(it);
            return v;
        }
        // G206: alloc's in-place collect by index reads `size()` items, so
        // none when it is 0: no closure runs, not even for a Skip's prefix
        // (a Skip over a vec::IntoIter isn't TrustedLen, so only here).
        if <I::IntoIter as Iterator>::__rsc_in_place::<T>() {
            if let (_, Some(0)) = it.size_hint() {
                return Vec::new();
            }
        }
        let first = match it.next() {
            Some(x) => x,
            None => return Vec::new(),
        };
        let (lower, _) = it.size_hint();
        let want = if lower == usize::MAX { lower } else { lower + 1 };
        let min = Vec::<T>::min_non_zero_cap();
        let mut v = Vec::with_capacity(if want > min { want } else { min });
        v.push(first);
        v.extend_desugared(it);
        v
    }
}

impl<T> Extend<T> for Vec<T> {
    fn extend<I: IntoIterator<Item = T>>(&mut self, iter: I) {
        if <I::IntoIter as Iterator>::__rsc_spec() & 1 != 0 {
            let it = iter.into_iter();
            match it.size_hint().1 {
                Some(n) => self.reserve(n),
                None => capacity_overflow(),
            }
            self.extend_trusted(it);
        } else {
            self.extend_desugared(iter.into_iter());
        }
    }
    fn extend_one(&mut self, item: T) {
        self.push(item);
    }
    fn extend_reserve(&mut self, additional: usize) {
        self.reserve(additional);
    }
}

/// G185: alloc's `From<&[T]>` (`slice.into()`, `Vec::from(&s[..])`): a
/// clone of each element, capacity exactly `len` (to_vec).
impl<'a, T: Clone> super::convert::From<&'a [T]> for Vec<T> {
    fn from(s: &'a [T]) -> Vec<T> {
        super::slice::SliceCloneExt::to_vec(s)
    }
}

/// G210: alloc's `TryFrom<Vec<T>> for [T; N]` (`vec.try_into()`): the Vec
/// back as the error unless its length is N; else its items, read out
/// whole, and the buffer freed (len 0 first, as alloc's set_len(0)).
impl<T, const N: usize> super::convert::TryFrom<Vec<T>> for [T; N] {
    type Error = Vec<T>;
    fn try_from(vec: Vec<T>) -> super::result::Result<[T; N], Vec<T>> {
        let mut vec = vec;
        if vec.len != size_of::<[u8; N]>() {
            return super::result::Result::Err(vec);
        }
        vec.len = 0;
        super::result::Result::Ok(unsafe { ptr_read(vec.ptr as *const [T; N]) })
    }
}

/// G9, G138: core's copying Extend (`partition` and `unzip` into a
/// Vec<T> from `&T` items): each item copied, through Extend<T>'s.
impl<'a, T: Copy + 'a> Extend<&'a T> for Vec<T> {
    fn extend<I: IntoIterator<Item = &'a T>>(&mut self, iter: I) {
        Extend::extend(self, iter.into_iter().copied())
    }
    fn extend_one(&mut self, item: &'a T) {
        self.push(*item);
    }
    fn extend_reserve(&mut self, additional: usize) {
        self.reserve(additional);
    }
}

/// Lexicographic, as the slices' (rustc's). In a module of its own:
/// `Option` here is the prelude's, the one PartialOrd names (core's in the
/// host build).
mod ord {
    use super::super::cmp::{Ord, Ordering, PartialOrd};
    use super::Vec;

    impl<T: PartialOrd> PartialOrd for Vec<T> {
        fn partial_cmp(&self, other: &Vec<T>) -> Option<Ordering> {
            PartialOrd::partial_cmp(self.as_slice(), other.as_slice())
        }
    }

    impl<T: Ord> Ord for Vec<T> {
        fn cmp(&self, other: &Vec<T>) -> Ordering {
            Ord::cmp(self.as_slice(), other.as_slice())
        }
    }
}

// ---- G70: AsRef and AsMut (alloc's for Vec) ----

impl<T> super::convert::AsRef<[T]> for Vec<T> {
    fn as_ref(&self) -> &[T] {
        self.as_slice()
    }
}

impl<T> super::convert::AsMut<[T]> for Vec<T> {
    fn as_mut(&mut self) -> &mut [T] {
        self.as_mut_slice()
    }
}

impl<T> super::convert::AsRef<Vec<T>> for Vec<T> {
    fn as_ref(&self) -> &Vec<T> {
        self
    }
}

impl<T> super::convert::AsMut<Vec<T>> for Vec<T> {
    fn as_mut(&mut self) -> &mut Vec<T> {
        self
    }
}
