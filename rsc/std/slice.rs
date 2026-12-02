//! `[T]` methods, as traits in the prelude (rsc has `len` and `is_empty`
//! built in; sort_by and sort_by_key take closures), and the slice
//! iterators `Iter` and `IterMut` (std::slice's), with IntoIterator for
//! `&[T]` and `&mut [T]`.

use super::intrinsics::{align_of, panic_bounds, ptr_add, ptr_read, ptr_write, rs_alloc, rs_dealloc, size_of, slice_from_raw_parts, slice_from_raw_parts_mut};
use super::clone::Clone;
use super::fmt;
use super::iter::{DoubleEndedIterator, ExactSizeIterator, IntoIterator, Iterator};
use super::option::Option::{self, None, Some};
use super::result::Result::{self, Err, Ok};
use super::cmp::{Ord, Ordering, PartialEq, PartialOrd};
use super::vec::Vec;
use super::iter::{Range, RangeFrom, RangeFull, RangeInclusive, RangeTo, RangeToInclusive};
use super::borrow::Borrow;
use super::string::String;

/// The methods are provided, over `__rsc_s`/`__rsc_m` (the slice
/// itself): one fn each, `impl SliceExt<T> for [T]` only those two.
pub trait SliceExt<T> {
    fn __rsc_s(&self) -> &[T];
    fn __rsc_m(&mut self) -> &mut [T];

    fn first(&self) -> Option<&T> {
        let s = self.__rsc_s();
        if s.len() == 0 { None } else { Some(&s[0]) }
    }

    fn last(&self) -> Option<&T> {
        let s = self.__rsc_s();
        let n = s.len();
        if n == 0 { None } else { Some(&s[n - 1]) }
    }

    fn first_mut(&mut self) -> Option<&mut T> {
        let s = self.__rsc_m();
        if s.len() == 0 { None } else { Some(&mut s[0]) }
    }

    fn last_mut(&mut self) -> Option<&mut T> {
        let s = self.__rsc_m();
        let n = s.len();
        if n == 0 { None } else { Some(&mut s[n - 1]) }
    }

    /// G60: by an index or a range (core's SliceIndex).
    /// (`T: 'a`: the result doesn't name T, so it isn't implied.)
    fn get<'a, I: SliceIndex<[T]>>(&'a self, index: I) -> Option<&'a I::Output>
    where
        T: 'a,
    {
        let s = self.__rsc_s();
        index.get(s)
    }

    fn get_mut<'a, I: SliceIndex<[T]>>(&'a mut self, index: I) -> Option<&'a mut I::Output>
    where
        T: 'a,
    {
        let s = self.__rsc_m();
        index.get_mut(s)
    }

    #[track_caller]
    fn swap(&mut self, a: usize, b: usize) {
        let s = self.__rsc_m();
        let n = s.len();
        if a >= n {
            panic_bounds(a, n);
        }
        if b >= n {
            panic_bounds(b, n);
        }
        let pa = &mut s[a] as *mut T;
        let pb = &mut s[b] as *mut T;
        unsafe {
            let t = ptr_read(pa as *const T);
            ptr_write(pa, ptr_read(pb as *const T));
            ptr_write(pb, t);
        }
    }

    fn reverse(&mut self) {
        let s = self.__rsc_m();
        let n = s.len();
        for i in 0..n / 2 {
            SliceExt::swap(s, i, n - 1 - i);
        }
    }

    /// G166: core's (its assert's text); three reversals in place of its
    /// ptr_rotate, the same result (elements are only moved).
    fn rotate_left(&mut self, mid: usize) {
        let s = self.__rsc_m();
        if mid > s.len() {
            panic!("assertion failed: mid <= self.len()");
        }
        SliceExt::reverse(&mut s[..mid]);
        SliceExt::reverse(&mut s[mid..]);
        SliceExt::reverse(s);
    }

    /// G166: core's, as rotate_left by `len - k`.
    fn rotate_right(&mut self, k: usize) {
        let s = self.__rsc_m();
        if k > s.len() {
            panic!("assertion failed: k <= self.len()");
        }
        let mid = s.len() - k;
        SliceExt::reverse(&mut s[..mid]);
        SliceExt::reverse(&mut s[mid..]);
        SliceExt::reverse(s);
    }

    #[track_caller]
    fn split_at(&self, mid: usize) -> (&[T], &[T]) {
        let s = self.__rsc_s();
        if mid > s.len() {
            panic!("mid > len");
        }
        (&s[..mid], &s[mid..])
    }

    /// core's: both halves of one `&mut`, by raw parts (they don't
    /// overlap).
    #[track_caller]
    fn split_at_mut(&mut self, mid: usize) -> (&mut [T], &mut [T]) {
        let s = self.__rsc_m();
        let n = s.len();
        if mid > n {
            panic!("mid > len");
        }
        let p = s as *mut [T] as *mut T;
        unsafe { (slice_from_raw_parts_mut(p, mid), slice_from_raw_parts_mut(ptr_add(p, mid), n - mid)) }
    }

    fn split_first(&self) -> Option<(&T, &[T])> {
        let s = self.__rsc_s();
        if s.len() == 0 { None } else { Some((&s[0], &s[1..])) }
    }

    fn split_last(&self) -> Option<(&T, &[T])> {
        let s = self.__rsc_s();
        let n = s.len();
        if n == 0 { None } else { Some((&s[n - 1], &s[..n - 1])) }
    }

    fn split_first_mut(&mut self) -> Option<(&mut T, &mut [T])> {
        let s = self.__rsc_m();
        if s.len() == 0 {
            return None;
        }
        let (a, b) = SliceExt::split_at_mut(s, 1);
        Some((&mut a[0], b))
    }

    fn split_last_mut(&mut self) -> Option<(&mut T, &mut [T])> {
        let s = self.__rsc_m();
        let n = s.len();
        if n == 0 {
            return None;
        }
        let (a, b) = SliceExt::split_at_mut(s, n - 1);
        Some((&mut b[0], a))
    }

    fn as_ptr(&self) -> *const T {
        self.__rsc_s() as *const [T] as *const T
    }

    fn as_mut_ptr(&mut self) -> *mut T {
        self.__rsc_m() as *mut [T] as *mut T
    }

    /// `as_ptr()` to one past the last item (`add(len)`, as core's).
    fn as_ptr_range(&self) -> Range<*const T> {
        let s = self.__rsc_s();
        let p = s as *const [T] as *const T;
        Range { start: p, end: unsafe { ptr_add(p as *mut T, s.len()) as *const T } }
    }

    fn iter(&self) -> Iter<'_, T> {
        let s = self.__rsc_s();
        Iter::new(s)
    }

    fn iter_mut(&mut self) -> IterMut<'_, T> {
        let s = self.__rsc_m();
        IterMut::new(s)
    }

    /// G60: core's, each with its panic at the caller.
    #[track_caller]
    fn chunks(&self, chunk_size: usize) -> Chunks<'_, T> {
        let s = self.__rsc_s();
        if chunk_size == 0 {
            panic!("chunk size must be non-zero");
        }
        Chunks { v: s, chunk_size }
    }

    #[track_caller]
    fn chunks_mut(&mut self, chunk_size: usize) -> ChunksMut<'_, T> {
        let s = self.__rsc_m();
        if chunk_size == 0 {
            panic!("chunk size must be non-zero");
        }
        ChunksMut { ptr: s as *mut [T] as *mut T, len: s.len(), chunk_size, _life: None }
    }

    #[track_caller]
    fn chunks_exact(&self, chunk_size: usize) -> ChunksExact<'_, T> {
        let s = self.__rsc_s();
        if chunk_size == 0 {
            panic!("chunk size must be non-zero");
        }
        let fst = s.len() - s.len() % chunk_size;
        ChunksExact { v: &s[..fst], rem: &s[fst..], chunk_size }
    }

    #[track_caller]
    fn rchunks(&self, chunk_size: usize) -> RChunks<'_, T> {
        let s = self.__rsc_s();
        if chunk_size == 0 {
            panic!("chunk size must be non-zero");
        }
        RChunks { v: s, chunk_size }
    }

    #[track_caller]
    /// G224: core's Split (the items between matches; a match at an end
    /// gives an empty one), RSplit (the same from the back) and SplitN
    /// (at most n, the last the rest).
    fn split<F: FnMut(&T) -> bool>(&self, pred: F) -> Split<'_, T, F> {
        Split { v: self.__rsc_s(), pred, finished: false }
    }
    fn rsplit<F: FnMut(&T) -> bool>(&self, pred: F) -> RSplit<'_, T, F> {
        RSplit { inner: Split { v: self.__rsc_s(), pred, finished: false } }
    }
    fn splitn<F: FnMut(&T) -> bool>(&self, n: usize, pred: F) -> SplitN<'_, T, F> {
        SplitN { inner: Split { v: self.__rsc_s(), pred, finished: false }, count: n }
    }
    fn windows(&self, size: usize) -> Windows<'_, T> {
        let s = self.__rsc_s();
        if size == 0 {
            panic!("window size must be non-zero");
        }
        Windows { v: s, size }
    }

    fn sort_by<F: FnMut(&T, &T) -> Ordering>(&mut self, mut compare: F) {
        let s = self.__rsc_m();
        insertion_sort(s, |a: &T, b: &T| compare(a, b) == Ordering::Less)
    }

    /// `f` twice per comparison, `f(a) < f(b)`, as rustc's.
    fn sort_by_key<K: Ord, F: FnMut(&T) -> K>(&mut self, mut f: F) {
        let s = self.__rsc_m();
        insertion_sort(s, |a: &T, b: &T| f(a) < f(b))
    }

    /// G72: the stable sort, as sort_unstable is (rustc's for up to 20
    /// elements: the same comparisons; README's Known differences).
    fn sort_unstable_by<F: FnMut(&T, &T) -> Ordering>(&mut self, compare: F) {
        SliceExt::sort_by(self.__rsc_m(), compare)
    }

    fn sort_unstable_by_key<K: Ord, F: FnMut(&T) -> K>(&mut self, f: F) {
        SliceExt::sort_by_key(self.__rsc_m(), f)
    }

    /// G97: core 1.97's search (halving `size`, `base` moving unless
    /// Greater): `f`'s calls on the same elements, in the same order.
    fn binary_search_by<'a, F: FnMut(&'a T) -> Ordering>(&'a self, mut f: F) -> Result<usize, usize>
    where
        T: 'a,
    {
        let s = self.__rsc_s();
        let mut size = s.len();
        if size == 0 {
            return Err(0);
        }
        let mut base = 0;
        while size > 1 {
            let half = size / 2;
            let mid = base + half;
            if f(&s[mid]) != Ordering::Greater {
                base = mid;
            }
            size -= half;
        }
        match f(&s[base]) {
            Ordering::Equal => Ok(base),
            Ordering::Less => Err(base + 1),
            Ordering::Greater => Err(base),
        }
    }

    fn binary_search_by_key<'a, B: Ord, F: FnMut(&'a T) -> B>(&'a self, b: &B, mut f: F) -> Result<usize, usize>
    where
        T: 'a,
    {
        SliceExt::binary_search_by(self.__rsc_s(), |k: &'a T| Ord::cmp(&f(k), b))
    }

    /// core's: the first index where `pred` is false. core's goes through
    /// binary_search_by with a Less/Greater closure; this is that loop
    /// written out (the same `pred` calls in the same order), so a
    /// partition_point is one instance, not three (btree-mono).
    fn partition_point<P: FnMut(&T) -> bool>(&self, mut pred: P) -> usize {
        let s = self.__rsc_s();
        let mut size = s.len();
        if size == 0 {
            return 0;
        }
        let mut base = 0;
        while size > 1 {
            let half = size / 2;
            let mid = base + half;
            if pred(&s[mid]) {
                base = mid;
            }
            size -= half;
        }
        if pred(&s[base]) {
            base + 1
        } else {
            base
        }
    }
}

impl<T> SliceExt<T> for [T] {
    fn __rsc_s(&self) -> &[T] {
        self
    }
    fn __rsc_m(&mut self) -> &mut [T] {
        self
    }
}

/// rustc's stable sort for up to 20 elements, an insertion sort (each
/// element moved down while `is_less(it, the one before)`): the same
/// comparisons in the same order. rustc sorts a longer slice with
/// driftsort, to the same order but by other comparisons. As rustc's, a
/// zero-sized T isn't compared at all.
fn insertion_sort<T, F: FnMut(&T, &T) -> bool>(v: &mut [T], mut is_less: F) {
    if size_of::<T>() == 0 {
        return;
    }
    for i in 1..v.len() {
        let mut j = i;
        while j > 0 && is_less(&v[j], &v[j - 1]) {
            SliceExt::swap(v, j, j - 1);
            j -= 1;
        }
    }
}

// ---- the slice iterators: rustc's (ptr, end) pairs ----
//
// `ptr` is the next item and `end` one past the last, so `next` is a
// compare, a load and an add, with no index or bounds check. For a
// zero-sized T, which has no addresses to walk, `ptr` stays put and `end`
// is `ptr` plus the items left in bytes (rustc's representation too).
// `_life` holds the borrow's lifetime (rsc has no PhantomData yet); it is
// always None.

/// `p`'s address. (rsc has no pointer-to-integer cast: the pointer's bits,
/// read as a usize.)
pub(crate) fn addr<T>(p: *mut T) -> usize {
    unsafe { ptr_read(&p as *const *mut T as *const usize) }
}

/// `p` plus `n` bytes, wrapping (`n` as usize::MAX - k is minus k + 1).
pub(crate) fn byte_add<T>(p: *mut T, n: usize) -> *mut T {
    unsafe { ptr_add(p as *mut u8, n) as *mut T }
}

/// The items from `ptr` to `end`.
pub(crate) fn items_between<T>(ptr: *mut T, end: *mut T) -> usize {
    let d = addr(end) - addr(ptr);
    if size_of::<T>() == 0 { d } else { d / size_of::<T>() }
}

/// One past `p`'s `len` items (in bytes for a zero-sized T).
pub(crate) fn end_of<T>(p: *mut T, len: usize) -> *mut T {
    if size_of::<T>() == 0 { byte_add(p, len) } else { unsafe { ptr_add(p, len) } }
}

/// `<[T]>::iter`'s.
pub struct Iter<'a, T> {
    ptr: *mut T,
    end: *mut T,
    _life: Option<&'a T>,
}

impl<'a, T> Iter<'a, T> {
    fn new(s: &'a [T]) -> Iter<'a, T> {
        let p = s as *const [T] as *const T as *mut T;
        Iter { ptr: p, end: end_of(p, s.len()), _life: None }
    }

    /// What is left.
    pub fn as_slice(&self) -> &'a [T] {
        unsafe { slice_from_raw_parts(self.ptr as *const T, items_between(self.ptr, self.end)) }
    }
}

impl<'a, T> Clone for Iter<'a, T> {
    fn clone(&self) -> Iter<'a, T> {
        Iter { ptr: self.ptr, end: self.end, _life: None }
    }
}

impl<'a, T> Iterator for Iter<'a, T> {
    type Item = &'a T;
    fn __rsc_spec() -> u8 {
        7
    }
    fn next(&mut self) -> Option<&'a T> {
        let r = self.ptr;
        if r == self.end {
            return None;
        }
        if size_of::<T>() == 0 {
            self.end = byte_add(self.end, usize::MAX);
        } else {
            self.ptr = unsafe { ptr_add(r, 1) };
        }
        Some(unsafe { &*r })
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        let n = items_between(self.ptr, self.end);
        (n, Some(n))
    }
    fn count(self) -> usize {
        items_between(self.ptr, self.end)
    }
    fn nth(&mut self, n: usize) -> Option<&'a T> {
        if n >= items_between(self.ptr, self.end) {
            if size_of::<T>() == 0 { self.end = self.ptr } else { self.ptr = self.end }
            return None;
        }
        if size_of::<T>() == 0 {
            self.end = byte_add(self.end, usize::MAX - n);
            return Some(unsafe { &*self.ptr });
        }
        let r = unsafe { ptr_add(self.ptr, n) };
        self.ptr = unsafe { ptr_add(r, 1) };
        Some(unsafe { &*r })
    }
}

impl<'a, T> DoubleEndedIterator for Iter<'a, T> {
    fn next_back(&mut self) -> Option<&'a T> {
        if self.ptr == self.end {
            return None;
        }
        if size_of::<T>() == 0 {
            self.end = byte_add(self.end, usize::MAX);
            return Some(unsafe { &*self.ptr });
        }
        self.end = unsafe { ptr_add(self.end, usize::MAX) };
        Some(unsafe { &*self.end })
    }
    fn nth_back(&mut self, n: usize) -> Option<&'a T> {
        if n >= items_between(self.ptr, self.end) {
            self.end = self.ptr;
            return None;
        }
        if size_of::<T>() == 0 {
            self.end = byte_add(self.end, usize::MAX - n);
            return Some(unsafe { &*self.ptr });
        }
        self.end = unsafe { ptr_add(self.end, usize::MAX - n) };
        Some(unsafe { &*self.end })
    }
}

impl<'a, T> ExactSizeIterator for Iter<'a, T> {}

/// `<[T]>::iter_mut`'s: as Iter (each item is handed out once).
pub struct IterMut<'a, T> {
    ptr: *mut T,
    end: *mut T,
    _life: Option<&'a mut T>,
}

impl<'a, T> IterMut<'a, T> {
    fn new(s: &'a mut [T]) -> IterMut<'a, T> {
        let n = s.len();
        let p = s as *mut [T] as *mut T;
        IterMut { ptr: p, end: end_of(p, n), _life: None }
    }

    /// What is left, for `'a`.
    pub fn into_slice(self) -> &'a mut [T] {
        unsafe { slice_from_raw_parts_mut(self.ptr, items_between(self.ptr, self.end)) }
    }
}

impl<'a, T> Iterator for IterMut<'a, T> {
    type Item = &'a mut T;
    fn __rsc_spec() -> u8 {
        7
    }
    fn next(&mut self) -> Option<&'a mut T> {
        let r = self.ptr;
        if r == self.end {
            return None;
        }
        if size_of::<T>() == 0 {
            self.end = byte_add(self.end, usize::MAX);
        } else {
            self.ptr = unsafe { ptr_add(r, 1) };
        }
        Some(unsafe { &mut *r })
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        let n = items_between(self.ptr, self.end);
        (n, Some(n))
    }
    fn count(self) -> usize {
        items_between(self.ptr, self.end)
    }
    fn nth(&mut self, n: usize) -> Option<&'a mut T> {
        if n >= items_between(self.ptr, self.end) {
            if size_of::<T>() == 0 { self.end = self.ptr } else { self.ptr = self.end }
            return None;
        }
        if size_of::<T>() == 0 {
            self.end = byte_add(self.end, usize::MAX - n);
            return Some(unsafe { &mut *self.ptr });
        }
        let r = unsafe { ptr_add(self.ptr, n) };
        self.ptr = unsafe { ptr_add(r, 1) };
        Some(unsafe { &mut *r })
    }
}

impl<'a, T> DoubleEndedIterator for IterMut<'a, T> {
    fn next_back(&mut self) -> Option<&'a mut T> {
        if self.ptr == self.end {
            return None;
        }
        if size_of::<T>() == 0 {
            self.end = byte_add(self.end, usize::MAX);
            return Some(unsafe { &mut *self.ptr });
        }
        self.end = unsafe { ptr_add(self.end, usize::MAX) };
        Some(unsafe { &mut *self.end })
    }
    fn nth_back(&mut self, n: usize) -> Option<&'a mut T> {
        if n >= items_between(self.ptr, self.end) {
            self.end = self.ptr;
            return None;
        }
        if size_of::<T>() == 0 {
            self.end = byte_add(self.end, usize::MAX - n);
            return Some(unsafe { &mut *self.ptr });
        }
        self.end = unsafe { ptr_add(self.end, usize::MAX - n) };
        Some(unsafe { &mut *self.end })
    }
}

impl<'a, T> ExactSizeIterator for IterMut<'a, T> {}

impl<'a, T> IntoIterator for &'a [T] {
    type Item = &'a T;
    type IntoIter = Iter<'a, T>;
    fn into_iter(self) -> Iter<'a, T> {
        Iter::new(self)
    }
}

impl<'a, T> IntoIterator for &'a mut [T] {
    type Item = &'a mut T;
    type IntoIter = IterMut<'a, T>;
    fn into_iter(self) -> IterMut<'a, T> {
        IterMut::new(self)
    }
}

// ---- G60: get and get_mut by an index or a range ----

/// core's SliceIndex (`get`/`get_mut`'s argument): a usize, a Range or a
/// RangeInclusive of usize, and G71's other ranges.
pub trait SliceIndex<S: ?Sized> {
    type Output: ?Sized;
    fn get(self, s: &S) -> Option<&Self::Output>;
    fn get_mut(self, s: &mut S) -> Option<&mut Self::Output>;
}

impl<T> SliceIndex<[T]> for usize {
    type Output = T;
    fn get(self, s: &[T]) -> Option<&T> {
        if self < s.len() { Some(&s[self]) } else { None }
    }
    fn get_mut(self, s: &mut [T]) -> Option<&mut T> {
        if self < s.len() { Some(&mut s[self]) } else { None }
    }
}

impl<T> SliceIndex<[T]> for Range<usize> {
    type Output = [T];
    fn get(self, s: &[T]) -> Option<&[T]> {
        if self.start > self.end || self.end > s.len() { None } else { Some(&s[self.start..self.end]) }
    }
    fn get_mut(self, s: &mut [T]) -> Option<&mut [T]> {
        if self.start > self.end || self.end > s.len() { None } else { Some(&mut s[self.start..self.end]) }
    }
}

/// core's: None for an end of usize::MAX, else the exclusive range (empty
/// at the end once the range is exhausted).
fn incl_range(r: RangeInclusive<usize>) -> Option<Range<usize>> {
    if r.end == usize::MAX {
        return None;
    }
    let start = if r.exhausted { r.end + 1 } else { r.start };
    Some(Range { start, end: r.end + 1 })
}

impl<T> SliceIndex<[T]> for RangeInclusive<usize> {
    type Output = [T];
    fn get(self, s: &[T]) -> Option<&[T]> {
        match incl_range(self) {
            Some(r) => r.get(s),
            None => None,
        }
    }
    fn get_mut(self, s: &mut [T]) -> Option<&mut [T]> {
        match incl_range(self) {
            Some(r) => r.get_mut(s),
            None => None,
        }
    }
}

// G71: the other ranges, as core's (each its Range's get).
impl<T> SliceIndex<[T]> for RangeFrom<usize> {
    type Output = [T];
    fn get(self, s: &[T]) -> Option<&[T]> {
        let n = s.len();
        Range { start: self.start, end: n }.get(s)
    }
    fn get_mut(self, s: &mut [T]) -> Option<&mut [T]> {
        let n = s.len();
        Range { start: self.start, end: n }.get_mut(s)
    }
}

impl<T> SliceIndex<[T]> for RangeTo<usize> {
    type Output = [T];
    fn get(self, s: &[T]) -> Option<&[T]> {
        Range { start: 0, end: self.end }.get(s)
    }
    fn get_mut(self, s: &mut [T]) -> Option<&mut [T]> {
        Range { start: 0, end: self.end }.get_mut(s)
    }
}

impl<T> SliceIndex<[T]> for RangeFull {
    type Output = [T];
    fn get(self, s: &[T]) -> Option<&[T]> {
        Some(s)
    }
    fn get_mut(self, s: &mut [T]) -> Option<&mut [T]> {
        Some(s)
    }
}

impl<T> SliceIndex<[T]> for RangeToInclusive<usize> {
    type Output = [T];
    fn get(self, s: &[T]) -> Option<&[T]> {
        RangeInclusive::new(0, self.end).get(s)
    }
    fn get_mut(self, s: &mut [T]) -> Option<&mut [T]> {
        RangeInclusive::new(0, self.end).get_mut(s)
    }
}

// ---- G60: chunks, chunks_mut, chunks_exact, rchunks, windows ----
//
// core's: the same items, size_hint, nth, last and back end (each one
// O(1)), TrustedLen and both TrustedRandomAccess kinds (`__rsc_spec` 7).

/// The chunks in `len` items (core's `div_ceil`).
fn n_chunks(len: usize, size: usize) -> usize {
    if len == 0 { 0 } else { (len - 1) / size + 1 }
}

/// `<[T]>::chunks`'s.
pub struct Chunks<'a, T> {
    v: &'a [T],
    chunk_size: usize,
}

impl<'a, T> Clone for Chunks<'a, T> {
    fn clone(&self) -> Chunks<'a, T> {
        Chunks { v: self.v, chunk_size: self.chunk_size }
    }
}

impl<'a, T> Iterator for Chunks<'a, T> {
    type Item = &'a [T];
    fn __rsc_spec() -> u8 {
        7
    }
    fn next(&mut self) -> Option<&'a [T]> {
        let v = self.v;
        if v.len() == 0 {
            return None;
        }
        let n = if v.len() < self.chunk_size { v.len() } else { self.chunk_size };
        self.v = &v[n..];
        Some(&v[..n])
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        let n = n_chunks(self.v.len(), self.chunk_size);
        (n, Some(n))
    }
    fn count(self) -> usize {
        n_chunks(self.v.len(), self.chunk_size)
    }
    fn nth(&mut self, n: usize) -> Option<&'a [T]> {
        let v = self.v;
        // n * chunk_size < len, without the product overflowing
        match n < n_chunks(v.len(), self.chunk_size) {
            true => {
                let rest = &v[n * self.chunk_size..];
                let k = if rest.len() < self.chunk_size { rest.len() } else { self.chunk_size };
                self.v = &rest[k..];
                Some(&rest[..k])
            }
            false => {
                self.v = &v[..0];
                None
            }
        }
    }
    fn last(self) -> Option<&'a [T]> {
        let v = self.v;
        if v.len() == 0 {
            return None;
        }
        Some(&v[(v.len() - 1) / self.chunk_size * self.chunk_size..])
    }
}

impl<'a, T> DoubleEndedIterator for Chunks<'a, T> {
    fn next_back(&mut self) -> Option<&'a [T]> {
        let v = self.v;
        if v.len() == 0 {
            return None;
        }
        let r = v.len() % self.chunk_size;
        let k = if r != 0 { r } else { self.chunk_size };
        self.v = &v[..v.len() - k];
        Some(&v[v.len() - k..])
    }
    fn nth_back(&mut self, n: usize) -> Option<&'a [T]> {
        let v = self.v;
        let len = n_chunks(v.len(), self.chunk_size);
        if n >= len {
            self.v = &v[..0];
            return None;
        }
        let start = (len - 1 - n) * self.chunk_size;
        let rest = v.len() - start;
        let end = start + if rest < self.chunk_size { rest } else { self.chunk_size };
        self.v = &v[..start];
        Some(&v[start..end])
    }
}

impl<'a, T> ExactSizeIterator for Chunks<'a, T> {}

/// `<[T]>::chunks_mut`'s: the rest as raw parts, each chunk handed out once.
pub struct ChunksMut<'a, T> {
    ptr: *mut T,
    len: usize,
    chunk_size: usize,
    _life: Option<&'a mut T>,
}

impl<'a, T> ChunksMut<'a, T> {
    /// `k` items from `at`, as a `&'a mut` (they are no longer in the rest).
    fn part(&self, at: usize, k: usize) -> &'a mut [T] {
        unsafe { slice_from_raw_parts_mut(ptr_add(self.ptr, at), k) }
    }
}

impl<'a, T> Iterator for ChunksMut<'a, T> {
    type Item = &'a mut [T];
    fn __rsc_spec() -> u8 {
        7
    }
    fn next(&mut self) -> Option<&'a mut [T]> {
        if self.len == 0 {
            return None;
        }
        let k = if self.len < self.chunk_size { self.len } else { self.chunk_size };
        let c = self.part(0, k);
        self.ptr = unsafe { ptr_add(self.ptr, k) };
        self.len -= k;
        Some(c)
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        let n = n_chunks(self.len, self.chunk_size);
        (n, Some(n))
    }
    fn count(self) -> usize {
        n_chunks(self.len, self.chunk_size)
    }
    fn nth(&mut self, n: usize) -> Option<&'a mut [T]> {
        match n < n_chunks(self.len, self.chunk_size) {
            true => {
                let start = n * self.chunk_size;
                let rest = self.len - start;
                let k = if rest < self.chunk_size { rest } else { self.chunk_size };
                let c = self.part(start, k);
                self.ptr = unsafe { ptr_add(self.ptr, start + k) };
                self.len = rest - k;
                Some(c)
            }
            false => {
                self.len = 0;
                None
            }
        }
    }
    fn last(self) -> Option<&'a mut [T]> {
        if self.len == 0 {
            return None;
        }
        let start = (self.len - 1) / self.chunk_size * self.chunk_size;
        Some(self.part(start, self.len - start))
    }
}

impl<'a, T> DoubleEndedIterator for ChunksMut<'a, T> {
    fn next_back(&mut self) -> Option<&'a mut [T]> {
        if self.len == 0 {
            return None;
        }
        let r = self.len % self.chunk_size;
        let k = if r != 0 { r } else { self.chunk_size };
        self.len -= k;
        Some(self.part(self.len, k))
    }
    fn nth_back(&mut self, n: usize) -> Option<&'a mut [T]> {
        let len = n_chunks(self.len, self.chunk_size);
        if n >= len {
            self.len = 0;
            return None;
        }
        let start = (len - 1 - n) * self.chunk_size;
        let rest = self.len - start;
        let k = if rest < self.chunk_size { rest } else { self.chunk_size };
        let c = self.part(start, k);
        self.len = start;
        Some(c)
    }
}

impl<'a, T> ExactSizeIterator for ChunksMut<'a, T> {}

/// `<[T]>::chunks_exact`'s: the last `len % chunk_size` items are the
/// remainder, never a chunk.
pub struct ChunksExact<'a, T> {
    v: &'a [T],
    rem: &'a [T],
    chunk_size: usize,
}

impl<'a, T> ChunksExact<'a, T> {
    pub fn remainder(&self) -> &'a [T] {
        self.rem
    }
}

impl<'a, T> Clone for ChunksExact<'a, T> {
    fn clone(&self) -> ChunksExact<'a, T> {
        ChunksExact { v: self.v, rem: self.rem, chunk_size: self.chunk_size }
    }
}

impl<'a, T> Iterator for ChunksExact<'a, T> {
    type Item = &'a [T];
    fn __rsc_spec() -> u8 {
        7
    }
    fn next(&mut self) -> Option<&'a [T]> {
        let v = self.v;
        if v.len() < self.chunk_size {
            return None;
        }
        self.v = &v[self.chunk_size..];
        Some(&v[..self.chunk_size])
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        let n = self.v.len() / self.chunk_size;
        (n, Some(n))
    }
    fn count(self) -> usize {
        self.v.len() / self.chunk_size
    }
    fn nth(&mut self, n: usize) -> Option<&'a [T]> {
        let v = self.v;
        match n < v.len() / self.chunk_size {
            true => {
                self.v = &v[n * self.chunk_size..];
                self.next()
            }
            false => {
                self.v = &v[..0];
                None
            }
        }
    }
    fn last(self) -> Option<&'a [T]> {
        let mut s = self;
        s.next_back()
    }
}

impl<'a, T> DoubleEndedIterator for ChunksExact<'a, T> {
    fn next_back(&mut self) -> Option<&'a [T]> {
        let v = self.v;
        if v.len() < self.chunk_size {
            return None;
        }
        let at = v.len() - self.chunk_size;
        self.v = &v[..at];
        Some(&v[at..])
    }
    fn nth_back(&mut self, n: usize) -> Option<&'a [T]> {
        let v = self.v;
        let len = v.len() / self.chunk_size;
        if n >= len {
            self.v = &v[..0];
            return None;
        }
        let start = (len - 1 - n) * self.chunk_size;
        self.v = &v[..start];
        Some(&v[start..start + self.chunk_size])
    }
}

impl<'a, T> ExactSizeIterator for ChunksExact<'a, T> {}

/// `<[T]>::rchunks`'s: chunks from the end; the short one is first.
pub struct RChunks<'a, T> {
    v: &'a [T],
    chunk_size: usize,
}

impl<'a, T> Clone for RChunks<'a, T> {
    fn clone(&self) -> RChunks<'a, T> {
        RChunks { v: self.v, chunk_size: self.chunk_size }
    }
}

impl<'a, T> Iterator for RChunks<'a, T> {
    type Item = &'a [T];
    fn __rsc_spec() -> u8 {
        7
    }
    fn next(&mut self) -> Option<&'a [T]> {
        let v = self.v;
        if v.len() == 0 {
            return None;
        }
        let k = if v.len() < self.chunk_size { v.len() } else { self.chunk_size };
        let at = v.len() - k;
        self.v = &v[..at];
        Some(&v[at..])
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        let n = n_chunks(self.v.len(), self.chunk_size);
        (n, Some(n))
    }
    fn count(self) -> usize {
        n_chunks(self.v.len(), self.chunk_size)
    }
    fn nth(&mut self, n: usize) -> Option<&'a [T]> {
        let v = self.v;
        match n < n_chunks(v.len(), self.chunk_size) {
            true => {
                let end = v.len() - n * self.chunk_size;
                let start = if end > self.chunk_size { end - self.chunk_size } else { 0 };
                self.v = &v[..start];
                Some(&v[start..end])
            }
            false => {
                self.v = &v[..0];
                None
            }
        }
    }
    fn last(self) -> Option<&'a [T]> {
        let v = self.v;
        if v.len() == 0 {
            return None;
        }
        let r = v.len() % self.chunk_size;
        let end = if r == 0 { self.chunk_size } else { r };
        Some(&v[..end])
    }
}

impl<'a, T> DoubleEndedIterator for RChunks<'a, T> {
    fn next_back(&mut self) -> Option<&'a [T]> {
        let v = self.v;
        if v.len() == 0 {
            return None;
        }
        let r = v.len() % self.chunk_size;
        let k = if r != 0 { r } else { self.chunk_size };
        self.v = &v[k..];
        Some(&v[..k])
    }
    fn nth_back(&mut self, n: usize) -> Option<&'a [T]> {
        let v = self.v;
        let len = n_chunks(v.len(), self.chunk_size);
        if n >= len {
            self.v = &v[..0];
            return None;
        }
        let end = v.len() - (len - 1 - n) * self.chunk_size;
        let start = if end > self.chunk_size { end - self.chunk_size } else { 0 };
        self.v = &v[end..];
        Some(&v[start..end])
    }
}

impl<'a, T> ExactSizeIterator for RChunks<'a, T> {}

/// G224: `<[T]>::split`'s, as core's.
pub struct Split<'a, T, P> {
    v: &'a [T],
    pred: P,
    finished: bool,
}

impl<'a, T, P: FnMut(&T) -> bool> Split<'a, T, P> {
    fn finish(&mut self) -> Option<&'a [T]> {
        if self.finished {
            return None;
        }
        self.finished = true;
        Some(self.v)
    }
}

impl<'a, T: fmt::Debug, P> fmt::Debug for Split<'a, T, P> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Split").field("v", &self.v).field("finished", &self.finished).finish()
    }
}

impl<'a, T, P: Clone> Clone for Split<'a, T, P> {
    fn clone(&self) -> Split<'a, T, P> {
        Split { v: self.v, pred: self.pred.clone(), finished: self.finished }
    }
}

impl<'a, T, P: FnMut(&T) -> bool> Iterator for Split<'a, T, P> {
    type Item = &'a [T];
    fn next(&mut self) -> Option<&'a [T]> {
        if self.finished {
            return None;
        }
        let v = self.v;
        let mut i = 0;
        while i < v.len() {
            if (self.pred)(&v[i]) {
                self.v = &v[i + 1..];
                return Some(&v[..i]);
            }
            i += 1;
        }
        self.finish()
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        if self.finished { (0, Some(0)) } else { (1, Some(self.v.len() + 1)) }
    }
}

impl<'a, T, P: FnMut(&T) -> bool> DoubleEndedIterator for Split<'a, T, P> {
    fn next_back(&mut self) -> Option<&'a [T]> {
        if self.finished {
            return None;
        }
        let v = self.v;
        let mut i = v.len();
        while i > 0 {
            i -= 1;
            if (self.pred)(&v[i]) {
                self.v = &v[..i];
                return Some(&v[i + 1..]);
            }
        }
        self.finish()
    }
}

/// G224: `<[T]>::rsplit`'s (core's: Split from the back).
pub struct RSplit<'a, T, P> {
    inner: Split<'a, T, P>,
}

impl<'a, T: fmt::Debug, P> fmt::Debug for RSplit<'a, T, P> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RSplit").field("inner", &self.inner).finish()
    }
}

impl<'a, T, P: FnMut(&T) -> bool> Iterator for RSplit<'a, T, P> {
    type Item = &'a [T];
    fn next(&mut self) -> Option<&'a [T]> {
        self.inner.next_back()
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.inner.size_hint()
    }
}

impl<'a, T, P: FnMut(&T) -> bool> DoubleEndedIterator for RSplit<'a, T, P> {
    fn next_back(&mut self) -> Option<&'a [T]> {
        self.inner.next()
    }
}

/// G224: `<[T]>::splitn`'s (core's GenericSplitN: the n-th item is the
/// rest, unsplit).
pub struct SplitN<'a, T, P> {
    inner: Split<'a, T, P>,
    count: usize,
}

impl<'a, T: fmt::Debug, P> fmt::Debug for SplitN<'a, T, P> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SplitN").field("inner", &self.inner).field("count", &self.count).finish()
    }
}

impl<'a, T, P: FnMut(&T) -> bool> Iterator for SplitN<'a, T, P> {
    type Item = &'a [T];
    fn next(&mut self) -> Option<&'a [T]> {
        match self.count {
            0 => None,
            1 => {
                self.count = 0;
                self.inner.finish()
            }
            _ => {
                self.count -= 1;
                self.inner.next()
            }
        }
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        let (lower, upper) = self.inner.size_hint();
        let count = self.count;
        let upper = match upper {
            Some(u) => Some(if u < count { u } else { count }),
            None => None,
        };
        (if lower < count { lower } else { count }, upper)
    }
}

/// `<[T]>::windows`'s.
pub struct Windows<'a, T> {
    v: &'a [T],
    size: usize,
}

impl<'a, T> Clone for Windows<'a, T> {
    fn clone(&self) -> Windows<'a, T> {
        Windows { v: self.v, size: self.size }
    }
}

impl<'a, T> Iterator for Windows<'a, T> {
    type Item = &'a [T];
    fn __rsc_spec() -> u8 {
        7
    }
    fn next(&mut self) -> Option<&'a [T]> {
        let v = self.v;
        if self.size > v.len() {
            return None;
        }
        self.v = &v[1..];
        Some(&v[..self.size])
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        let n = if self.size > self.v.len() { 0 } else { self.v.len() - self.size + 1 };
        (n, Some(n))
    }
    fn count(self) -> usize {
        if self.size > self.v.len() { 0 } else { self.v.len() - self.size + 1 }
    }
    fn nth(&mut self, n: usize) -> Option<&'a [T]> {
        let v = self.v;
        if n < v.len() && self.size <= v.len() - n {
            self.v = &v[n + 1..];
            return Some(&v[n..n + self.size]);
        }
        self.v = &v[..0];
        None
    }
    fn last(self) -> Option<&'a [T]> {
        let v = self.v;
        if self.size > v.len() {
            return None;
        }
        Some(&v[v.len() - self.size..])
    }
}

impl<'a, T> DoubleEndedIterator for Windows<'a, T> {
    fn next_back(&mut self) -> Option<&'a [T]> {
        self.nth_back(0)
    }
    fn nth_back(&mut self, n: usize) -> Option<&'a [T]> {
        let v = self.v;
        if n <= v.len() && self.size <= v.len() - n {
            let end = v.len() - n;
            self.v = &v[..end - 1];
            return Some(&v[end - self.size..end]);
        }
        self.v = &v[..0];
        None
    }
}

impl<'a, T> ExactSizeIterator for Windows<'a, T> {}

/// G38: `[S].join(sep)`: a String for String and &str items (with a
/// &str separator; a &String one too, as rustc infers it), a Vec<T> for
/// Vec<T> and &[T] items (with a &T or a &[T] separator); alloc's exact
/// capacities. One trait over the item type, as SliceConcatExt (two
/// would be E0034 in rsc), its separator a type parameter (core's
/// `Join<Separator>`).
pub trait StrJoinExt<S> {
    fn join<Sep>(&self, sep: Sep) -> <S as Joinable<Sep>>::Output
    where
        S: Joinable<Sep>;
}

impl<S> StrJoinExt<S> for [S] {
    fn join<Sep>(&self, sep: Sep) -> <S as Joinable<Sep>>::Output
    where
        S: Joinable<Sep>,
    {
        S::__rsc_join(self, sep)
    }
}

#[doc(hidden)]
pub trait Joinable<Sep>: Sized {
    type Output;
    fn __rsc_join(v: &[Self], sep: Sep) -> Self::Output;
}

impl<'s> Joinable<&'s str> for String {
    type Output = String;
    fn __rsc_join(v: &[String], sep: &'s str) -> String {
        join_strs(v, sep)
    }
}

impl<'s> Joinable<&'s String> for String {
    type Output = String;
    fn __rsc_join(v: &[String], sep: &'s String) -> String {
        join_strs(v, sep.as_str())
    }
}

impl<'a, 's> Joinable<&'s str> for &'a str {
    type Output = String;
    fn __rsc_join(v: &[&'a str], sep: &'s str) -> String {
        join_strs(v, sep)
    }
}

impl<'a, 's> Joinable<&'s String> for &'a str {
    type Output = String;
    fn __rsc_join(v: &[&'a str], sep: &'s String) -> String {
        join_strs(v, sep.as_str())
    }
}

impl<'s, T: Clone> Joinable<&'s T> for Vec<T> {
    type Output = Vec<T>;
    fn __rsc_join(v: &[Vec<T>], sep: &'s T) -> Vec<T> {
        join_slices(v, core_slice_of(sep))
    }
}

impl<'s, T: Clone> Joinable<&'s [T]> for Vec<T> {
    type Output = Vec<T>;
    fn __rsc_join(v: &[Vec<T>], sep: &'s [T]) -> Vec<T> {
        join_slices(v, sep)
    }
}

impl<'a, 's, T: Clone> Joinable<&'s T> for &'a [T] {
    type Output = Vec<T>;
    fn __rsc_join(v: &[&'a [T]], sep: &'s T) -> Vec<T> {
        join_slices(v, core_slice_of(sep))
    }
}

impl<'a, 's, T: Clone> Joinable<&'s [T]> for &'a [T] {
    type Output = Vec<T>;
    fn __rsc_join(v: &[&'a [T]], sep: &'s [T]) -> Vec<T> {
        join_slices(v, sep)
    }
}

/// `x` as a one-item slice (core's `slice::from_ref`).
fn core_slice_of<T>(x: &T) -> &[T] {
    unsafe { slice_from_raw_parts(x as *const T, 1) }
}

/// alloc's str join: the exact length reserved first.
fn join_strs<S: Borrow<str>>(v: &[S], sep: &str) -> String {
    let n = v.len();
    if n == 0 {
        return String::new();
    }
    let mut len = sep.len() * (n - 1);
    for x in v.iter() {
        len += Borrow::<str>::borrow(x).len();
    }
    let mut out = String::with_capacity(len);
    for i in 0..n {
        if i > 0 {
            out.push_str(sep);
        }
        out.push_str(Borrow::<str>::borrow(&v[i]));
    }
    out
}

/// alloc's slice join (by `&T` or `&[T]`): an empty Vec for no items,
/// else the exact length reserved, each item cloned in order.
fn join_slices<T: Clone, V: Borrow<[T]>>(v: &[V], sep: &[T]) -> Vec<T> {
    let n = v.len();
    if n == 0 {
        return Vec::new();
    }
    let mut len = sep.len() * (n - 1);
    for x in v.iter() {
        len += Borrow::<[T]>::borrow(x).len();
    }
    let mut out = Vec::with_capacity(len);
    for i in 0..n {
        if i > 0 {
            for e in sep.iter() {
                out.push(e.clone());
            }
        }
        for e in Borrow::<[T]>::borrow(&v[i]).iter() {
            out.push(e.clone());
        }
    }
    out
}

/// G38: `[S].concat()`: a String for String and &str items, a Vec<T> for
/// Vec<T> and &[T] ones (alloc's, exact capacity). One trait, the item
/// type choosing (`Concatable`): with two traits rsc calls
/// `[Vec<T>].concat()` ambiguous (E0034, a method candidate whose impl
/// bound fails isn't dropped).
pub trait SliceConcatExt {
    type Output;
    fn concat(&self) -> Self::Output;
}

impl<S: Concatable> SliceConcatExt for [S] {
    type Output = S::Output;
    fn concat(&self) -> S::Output {
        S::__rsc_concat(self)
    }
}

#[doc(hidden)]
pub trait Concatable: Sized {
    type Output;
    fn __rsc_concat(v: &[Self]) -> Self::Output;
}

impl Concatable for String {
    type Output = String;
    fn __rsc_concat(v: &[String]) -> String {
        join_strs(v, "")
    }
}

impl<'a> Concatable for &'a str {
    type Output = String;
    fn __rsc_concat(v: &[&'a str]) -> String {
        join_strs(v, "")
    }
}

impl<T: Clone> Concatable for Vec<T> {
    type Output = Vec<T>;
    fn __rsc_concat(v: &[Vec<T>]) -> Vec<T> {
        concat_slices(v)
    }
}

impl<'a, T: Clone> Concatable for &'a [T] {
    type Output = Vec<T>;
    fn __rsc_concat(v: &[&'a [T]]) -> Vec<T> {
        concat_slices(v)
    }
}

/// G160: `[[T; N]].concat()` (alloc's Concat for `[V] where V:
/// Borrow<[T]>`, the arrays), exact capacity.
impl<T: Clone, const N: usize> Concatable for [T; N] {
    type Output = Vec<T>;
    fn __rsc_concat(v: &[[T; N]]) -> Vec<T> {
        let mut out = Vec::with_capacity(v.len() * size_of::<[u8; N]>());
        for x in v.iter() {
            for e in x.iter() {
                out.push(e.clone());
            }
        }
        out
    }
}

fn concat_slices<T: Clone, V: Borrow<[T]>>(v: &[V]) -> Vec<T> {
    let mut len = 0;
    for x in v.iter() {
        len += Borrow::<[T]>::borrow(x).len();
    }
    let mut out = Vec::with_capacity(len);
    for x in v.iter() {
        for e in Borrow::<[T]>::borrow(x).iter() {
            out.push(e.clone());
        }
    }
    out
}

pub trait SliceCloneExt<T> {
    fn to_vec(&self) -> Vec<T>;
    fn fill(&mut self, value: T);
}

impl<T: Clone> SliceCloneExt<T> for [T] {
    /// Each element cloned in order, into a Vec of capacity `len`.
    fn to_vec(&self) -> Vec<T> {
        let mut v = Vec::with_capacity(self.len());
        for x in self.iter() {
            v.push(x.clone());
        }
        v
    }

    /// core's order: a clone into each element but the last, then `value`
    /// moved into the last (dropped when the slice is empty).
    fn fill(&mut self, value: T) {
        let n = self.len();
        if n == 0 {
            return;
        }
        for i in 0..n - 1 {
            self[i] = value.clone();
        }
        self[n - 1] = value;
    }
}

pub trait SliceCopyExt<T> {
    fn copy_from_slice(&mut self, src: &[T]);
    fn copy_within<R: super::iter::RangeBounds<usize>>(&mut self, src: R, dest: usize);
}

impl<T: Copy> SliceCopyExt<T> for [T] {
    #[track_caller]
    fn copy_from_slice(&mut self, src: &[T]) {
        if self.len() != src.len() {
            panic!("copy_from_slice: source slice length ({}) does not match destination slice length ({})", src.len(), self.len());
        }
        for i in 0..src.len() {
            self[i] = src[i];
        }
    }

    /// G252: core's (its range panics, then "dest is out of bounds"),
    /// a memmove: forward when the items move down, else backward.
    #[track_caller]
    fn copy_within<R: super::iter::RangeBounds<usize>>(&mut self, src: R, dest: usize) {
        let r = super::iter::slice_range(&src, self.len());
        let count = r.end - r.start;
        assert!(dest <= self.len() - count, "dest is out of bounds");
        if dest <= r.start {
            for i in 0..count {
                self[dest + i] = self[r.start + i];
            }
        } else {
            let mut i = count;
            while i > 0 {
                i -= 1;
                self[dest + i] = self[r.start + i];
            }
        }
    }}

/// G173: core's `slice::from_raw_parts` (no ub checks: rustc's are
/// debug-assertion only).
pub unsafe fn from_raw_parts<'a, T>(data: *const T, len: usize) -> &'a [T] {
    slice_from_raw_parts(data, len)
}

/// G254: core's `slice::from_ref` and `from_mut`: a one-item slice.
pub fn from_ref<T>(s: &T) -> &[T] {
    unsafe { slice_from_raw_parts(s as *const T, 1) }
}

pub fn from_mut<T>(s: &mut T) -> &mut [T] {
    unsafe { slice_from_raw_parts_mut(s as *mut T, 1) }
}

/// G173: core's `slice::from_raw_parts_mut`.
pub unsafe fn from_raw_parts_mut<'a, T>(data: *mut T, len: usize) -> &'a mut [T] {
    slice_from_raw_parts_mut(data, len)
}

/// G188: core's `[T; N]::as_slice` and `as_mut_slice` (inherent there;
/// an extension trait here, in the prelude).
pub trait ArrayExt<T> {
    fn as_slice(&self) -> &[T];
    fn as_mut_slice(&mut self) -> &mut [T];
}

impl<T, const N: usize> ArrayExt<T> for [T; N] {
    fn as_slice(&self) -> &[T] {
        self
    }
    fn as_mut_slice(&mut self) -> &mut [T] {
        self
    }
}

/// G158: core's inherent `[T; N]::map`, as a prelude trait (rsc has no
/// const params on traits): `U` is the trait's so the closure's
/// signature comes from the method's bound, and `Output` names `[U; N]`.
/// `f` once per element in order; the results go to a scratch block
/// (std-lite has no uninit array), read out whole. rustc's host build
/// picks core's inherent `map` first.
pub trait ArrayMapExt<T, U> {
    type Output;
    fn map<F: FnMut(T) -> U>(self, f: F) -> Self::Output;
}

impl<T, U, const N: usize> ArrayMapExt<T, U> for [T; N] {
    type Output = [U; N];
    fn map<F: FnMut(T) -> U>(self, f: F) -> [U; N] {
        let mut f = f;
        let (size, align) = (size_of::<[U; N]>(), align_of::<U>());
        let buf = unsafe { rs_alloc(size, align) } as *mut U;
        let mut i: usize = 0;
        for x in self {
            unsafe { ptr_write(ptr_add(buf, i), f(x)) };
            i += 1;
        }
        let out = unsafe { ptr_read(buf as *const [U; N]) };
        unsafe { rs_dealloc(buf as *mut u8, size, align) };
        out
    }
}

/// G152: core's array::TryFromSliceError: Debug `TryFromSliceError(())`,
/// Display its message (padded, a str's).
#[derive(Debug, Clone, Copy)]
pub struct TryFromSliceError(());

impl super::fmt::Display for TryFromSliceError {
    fn fmt(&self, f: &mut super::fmt::Formatter<'_>) -> super::fmt::Result {
        f.pad("could not convert slice to array")
    }
}

/// G152: core's `<[T; N]>::try_from(&[T])` (`T: Copy`): N elements copied
/// out, or the error for any other length. `size_of::<[u8; N]>()` is N,
/// and the read keeps the marker in a type (3.9).
impl<'a, T: Copy, const N: usize> super::convert::TryFrom<&'a [T]> for [T; N] {
    type Error = TryFromSliceError;
    fn try_from(a: &'a [T]) -> Result<[T; N], TryFromSliceError> {
        if a.len() != size_of::<[u8; N]>() {
            return Err(TryFromSliceError(()));
        }
        Ok(unsafe { ptr_read(SliceExt::as_ptr(a) as *const [T; N]) })
    }
}

/// G204: core's by-reference forms (no `T: Copy`): the same length check,
/// then the slice's pointer as an array reference with the slice's
/// lifetime, so borrowck ties the result to the slice.
impl<'a, T, const N: usize> super::convert::TryFrom<&'a [T]> for &'a [T; N] {
    type Error = TryFromSliceError;
    fn try_from(a: &'a [T]) -> Result<&'a [T; N], TryFromSliceError> {
        if a.len() != size_of::<[u8; N]>() {
            return Err(TryFromSliceError(()));
        }
        Ok(unsafe { &*(SliceExt::as_ptr(a) as *const [T; N]) })
    }
}

impl<'a, T, const N: usize> super::convert::TryFrom<&'a mut [T]> for &'a mut [T; N] {
    type Error = TryFromSliceError;
    fn try_from(a: &'a mut [T]) -> Result<&'a mut [T; N], TryFromSliceError> {
        if a.len() != size_of::<[u8; N]>() {
            return Err(TryFromSliceError(()));
        }
        Ok(unsafe { &mut *(SliceExt::as_mut_ptr(a) as *mut [T; N]) })
    }
}

/// G76: `a == b` across element types (`T: PartialEq<U>`, so
/// `[String] == [&str]`): the lengths, then each pair in order until one
/// differs, as core's SlicePartialEq (`ne` is `!eq`, as its not_equal).
pub(crate) fn eq_by<T: PartialEq<U>, U>(a: &[T], b: &[U]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

/// `[T]` methods for `T: PartialEq`, comparing as rustc's (an element
/// against the needle, a prefix or suffix as a slice `==`).
pub trait SliceEqExt<T> {
    fn contains(&self, x: &T) -> bool;
    fn starts_with(&self, needle: &[T]) -> bool;
    fn ends_with(&self, needle: &[T]) -> bool;
}

impl<T: PartialEq> SliceEqExt<T> for [T] {
    fn contains(&self, x: &T) -> bool {
        for i in 0..self.len() {
            if self[i] == *x {
                return true;
            }
        }
        false
    }

    fn starts_with(&self, needle: &[T]) -> bool {
        let n = needle.len();
        n <= self.len() && *needle == self[..n]
    }

    fn ends_with(&self, needle: &[T]) -> bool {
        let (m, n) = (self.len(), needle.len());
        n <= m && *needle == self[m - n..]
    }
}

/// `[T]` methods for `T: Ord`.
/// G60's is_sorted, on PartialOrd (core's exact `<=` calls: a long slice
/// is checked by chunks of 33, each chunk to its end).
pub trait SlicePartialOrdExt<T> {
    fn is_sorted(&self) -> bool;
}

impl<T: PartialOrd> SlicePartialOrdExt<T> for [T] {
    fn is_sorted(&self) -> bool {
        let n = self.len();
        if n < 33 {
            return SliceExt::windows(self, 2).all(|w: &[T]| w[0] <= w[1]);
        }
        let mut i = 0;
        while i < n - 33 {
            let chunk = &self[i..i + 33];
            if !SliceExt::windows(chunk, 2).fold(true, |acc: bool, w: &[T]| acc & (w[0] <= w[1])) {
                return false;
            }
            i += 32;
        }
        SliceExt::windows(&self[i..], 2).all(|w: &[T]| w[0] <= w[1])
    }
}

pub trait SliceOrdExt<T> {
    fn sort(&mut self);
    fn sort_unstable(&mut self);
    fn binary_search(&self, x: &T) -> Result<usize, usize>;
}

impl<T: Ord> SliceOrdExt<T> for [T] {
    /// Stable, by `<` (rustc's `T::lt`); see insertion_sort.
    fn sort(&mut self) {
        insertion_sort(self, |a: &T, b: &T| a < b)
    }

    fn sort_unstable(&mut self) {
        SliceOrdExt::sort(self)
    }

    /// rustc's search (halving `size`, `base` moving on Less or Equal):
    /// the same index among equal elements.
    fn binary_search(&self, x: &T) -> Result<usize, usize> {
        let mut size = self.len();
        if size == 0 {
            return Err(0);
        }
        let mut base = 0;
        while size > 1 {
            let half = size / 2;
            let mid = base + half;
            if Ord::cmp(&self[mid], x) != Ordering::Greater {
                base = mid;
            }
            size -= half;
        }
        match Ord::cmp(&self[base], x) {
            Ordering::Equal => Ok(base),
            Ordering::Less => Err(base + 1),
            Ordering::Greater => Err(base),
        }
    }
}

// ---- G70: AsRef and AsMut (core's for [T] and, G161, [T; N]) ----

impl<T> super::convert::AsRef<[T]> for [T] {
    fn as_ref(&self) -> &[T] {
        self
    }
}

impl<T> super::convert::AsMut<[T]> for [T] {
    fn as_mut(&mut self) -> &mut [T] {
        self
    }
}

impl<T, const N: usize> super::convert::AsRef<[T]> for [T; N] {
    fn as_ref(&self) -> &[T] {
        self
    }
}

impl<T, const N: usize> super::convert::AsMut<[T]> for [T; N] {
    fn as_mut(&mut self) -> &mut [T] {
        self
    }
}
