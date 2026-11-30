//! `[T]` methods, as traits in the prelude (rsc has `len` and `is_empty`
//! built in; sort_by and sort_by_key take closures), and the slice
//! iterators `Iter` and `IterMut` (std::slice's), with IntoIterator for
//! `&[T]` and `&mut [T]`.

use super::intrinsics::{panic_bounds, ptr_add, ptr_read, ptr_write, size_of, slice_from_raw_parts, slice_from_raw_parts_mut};
use super::clone::Clone;
use super::iter::{DoubleEndedIterator, ExactSizeIterator, IntoIterator, Iterator};
use super::option::Option::{self, None, Some};
use super::result::Result::{self, Err, Ok};
use super::cmp::{Ord, Ordering, PartialEq};
use super::vec::Vec;
use super::iter::Range;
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

    fn get(&self, index: usize) -> Option<&T> {
        let s = self.__rsc_s();
        if index < s.len() { Some(&s[index]) } else { None }
    }

    fn get_mut(&mut self, index: usize) -> Option<&mut T> {
        let s = self.__rsc_m();
        if index < s.len() { Some(&mut s[index]) } else { None }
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

    fn sort_by<F: FnMut(&T, &T) -> Ordering>(&mut self, mut compare: F) {
        let s = self.__rsc_m();
        insertion_sort(s, |a: &T, b: &T| compare(a, b) == Ordering::Less)
    }

    /// `f` twice per comparison, `f(a) < f(b)`, as rustc's.
    fn sort_by_key<K: Ord, F: FnMut(&T) -> K>(&mut self, mut f: F) {
        let s = self.__rsc_m();
        insertion_sort(s, |a: &T, b: &T| f(a) < f(b))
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
        3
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
        3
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

/// G38: `[S].join(sep)` for string-like S (alloc's: the exact length
/// reserved first). Core's join and concat are one generic `Join` and
/// `Concat`, which need G32 here.
pub trait StrJoinExt {
    fn join(&self, sep: &str) -> String;
}

impl<S: Borrow<str>> StrJoinExt for [S] {
    fn join(&self, sep: &str) -> String {
        let n = self.len();
        if n == 0 {
            return String::new();
        }
        let mut len = sep.len() * (n - 1);
        for x in self.iter() {
            len += Borrow::<str>::borrow(x).len();
        }
        let mut out = String::with_capacity(len);
        for i in 0..n {
            if i > 0 {
                out.push_str(sep);
            }
            out.push_str(Borrow::<str>::borrow(&self[i]));
        }
        out
    }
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
        StrJoinExt::join(v, "")
    }
}

impl<'a> Concatable for &'a str {
    type Output = String;
    fn __rsc_concat(v: &[&'a str]) -> String {
        StrJoinExt::join(v, "")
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
