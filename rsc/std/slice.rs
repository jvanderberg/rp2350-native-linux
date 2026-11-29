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

pub trait SliceExt<T> {
    fn first(&self) -> Option<&T>;
    fn last(&self) -> Option<&T>;
    fn first_mut(&mut self) -> Option<&mut T>;
    fn last_mut(&mut self) -> Option<&mut T>;
    fn get(&self, index: usize) -> Option<&T>;
    fn get_mut(&mut self, index: usize) -> Option<&mut T>;
    fn swap(&mut self, a: usize, b: usize);
    fn reverse(&mut self);
    fn split_at(&self, mid: usize) -> (&[T], &[T]);
    fn iter(&self) -> Iter<'_, T>;
    fn iter_mut(&mut self) -> IterMut<'_, T>;
    fn sort_by<F: FnMut(&T, &T) -> Ordering>(&mut self, compare: F);
    fn sort_by_key<K: Ord, F: FnMut(&T) -> K>(&mut self, f: F);
}

impl<T> SliceExt<T> for [T] {
    fn first(&self) -> Option<&T> {
        if self.len() == 0 { None } else { Some(&self[0]) }
    }

    fn last(&self) -> Option<&T> {
        let n = self.len();
        if n == 0 { None } else { Some(&self[n - 1]) }
    }

    fn first_mut(&mut self) -> Option<&mut T> {
        if self.len() == 0 { None } else { Some(&mut self[0]) }
    }

    fn last_mut(&mut self) -> Option<&mut T> {
        let n = self.len();
        if n == 0 { None } else { Some(&mut self[n - 1]) }
    }

    fn get(&self, index: usize) -> Option<&T> {
        if index < self.len() { Some(&self[index]) } else { None }
    }

    fn get_mut(&mut self, index: usize) -> Option<&mut T> {
        if index < self.len() { Some(&mut self[index]) } else { None }
    }

    #[track_caller]
    fn swap(&mut self, a: usize, b: usize) {
        let n = self.len();
        if a >= n {
            panic_bounds(a, n);
        }
        if b >= n {
            panic_bounds(b, n);
        }
        let pa = &mut self[a] as *mut T;
        let pb = &mut self[b] as *mut T;
        unsafe {
            let t = ptr_read(pa as *const T);
            ptr_write(pa, ptr_read(pb as *const T));
            ptr_write(pb, t);
        }
    }

    fn reverse(&mut self) {
        let n = self.len();
        for i in 0..n / 2 {
            SliceExt::swap(self, i, n - 1 - i);
        }
    }

    #[track_caller]
    fn split_at(&self, mid: usize) -> (&[T], &[T]) {
        if mid > self.len() {
            panic!("mid > len");
        }
        (&self[..mid], &self[mid..])
    }

    fn iter(&self) -> Iter<'_, T> {
        Iter::new(self)
    }

    fn iter_mut(&mut self) -> IterMut<'_, T> {
        IterMut::new(self)
    }

    fn sort_by<F: FnMut(&T, &T) -> Ordering>(&mut self, compare: F) {
        insertion_sort(self, ByCmp { f: compare })
    }

    /// `f` twice per comparison, `f(a) < f(b)`, as rustc's.
    fn sort_by_key<K: Ord, F: FnMut(&T) -> K>(&mut self, f: F) {
        insertion_sort(self, ByKey { f })
    }
}

/// insertion_sort's `is_less`. (G23: a trait, not a closure: a closure in
/// std makes rsc number a program's closures differently with std
/// imported than with std embedded.)
trait IsLess<T> {
    fn is_less(&mut self, a: &T, b: &T) -> bool;
}

/// `a < b` (rustc's `T::lt`).
struct Lt {}

impl<T: PartialOrd> IsLess<T> for Lt {
    fn is_less(&mut self, a: &T, b: &T) -> bool {
        a < b
    }
}

struct ByCmp<F> {
    f: F,
}

impl<T, F: FnMut(&T, &T) -> Ordering> IsLess<T> for ByCmp<F> {
    fn is_less(&mut self, a: &T, b: &T) -> bool {
        (self.f)(a, b) == Ordering::Less
    }
}

struct ByKey<F> {
    f: F,
}

impl<T, K: Ord, F: FnMut(&T) -> K> IsLess<T> for ByKey<F> {
    fn is_less(&mut self, a: &T, b: &T) -> bool {
        (self.f)(a) < (self.f)(b)
    }
}

/// rustc's stable sort for up to 20 elements, an insertion sort (each
/// element moved down while `is_less(it, the one before)`): the same
/// comparisons in the same order. rustc sorts a longer slice with
/// driftsort, to the same order but by other comparisons. As rustc's, a
/// zero-sized T isn't compared at all.
fn insertion_sort<T, L: IsLess<T>>(v: &mut [T], is_less: L) {
    if size_of::<T>() == 0 {
        return;
    }
    let mut is_less = is_less;
    for i in 1..v.len() {
        let mut j = i;
        while j > 0 && is_less.is_less(&v[j], &v[j - 1]) {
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

pub trait SliceCopyExt<T> {
    fn to_vec(&self) -> Vec<T>;
    fn fill(&mut self, value: T);
    fn copy_from_slice(&mut self, src: &[T]);
}

impl<T: Copy> SliceCopyExt<T> for [T] {
    fn to_vec(&self) -> Vec<T> {
        let mut v = Vec::with_capacity(self.len());
        v.extend_from_slice(self);
        v
    }

    fn fill(&mut self, value: T) {
        for i in 0..self.len() {
            self[i] = value;
        }
    }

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
        insertion_sort(self, Lt {})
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
