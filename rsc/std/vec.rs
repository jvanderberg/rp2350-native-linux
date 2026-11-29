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

pub struct Vec<T> {
    ptr: *mut T,
    cap: usize,
    len: usize,
}

fn capacity_overflow() -> ! {
    panic!("capacity overflow")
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
        let size = size_of::<T>();
        let align = align_of::<T>();
        if cap > (isize::MAX as usize - (align - 1)) / size {
            capacity_overflow();
        }
        let p = unsafe {
            if self.cap == 0 {
                rs_alloc(cap * size, align)
            } else {
                rs_realloc(self.ptr as *mut u8, self.cap * size, align, cap * size)
            }
        };
        self.ptr = p as *mut T;
        self.cap = cap;
    }

    /// Room for `additional` more, amortized (RawVec::grow_amortized).
    fn grow(&mut self, additional: usize) {
        let size = size_of::<T>();
        if size == 0 || additional > usize::MAX - self.len {
            capacity_overflow();
        }
        let need = self.len + additional;
        let mut cap = self.cap * 2;
        if cap < need {
            cap = need;
        }
        let min = if size == 1 { 8 } else if size <= 1024 { 4 } else { 1 };
        if cap < min {
            cap = min;
        }
        self.set_cap(cap);
    }

    pub fn reserve(&mut self, additional: usize) {
        if self.cap - self.len < additional {
            self.grow(additional);
        }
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
        for i in len..old {
            drop(unsafe { ptr_read(self.at(i) as *const T) });
        }
    }

    pub fn clear(&mut self) {
        self.truncate(0);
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

    pub fn get(&self, index: usize) -> Option<&T> {
        if index < self.len { Some(unsafe { &*self.at(index) }) } else { None }
    }

    pub fn get_mut(&mut self, index: usize) -> Option<&mut T> {
        if index < self.len { Some(unsafe { &mut *self.at(index) }) } else { None }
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
        let len = self.len;
        if len <= 1 {
            return;
        }
        let mut w = 1;
        for r in 1..len {
            if unsafe { *self.at(r) == *self.at(w - 1) } {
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
