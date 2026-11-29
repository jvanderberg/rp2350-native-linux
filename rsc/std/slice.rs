//! `[T]` methods that need no closures or iterators, as traits in the
//! prelude (rsc has `len` and `is_empty` built in).

use super::intrinsics::{panic_bounds, ptr_read, ptr_write};
use super::option::Option::{self, None, Some};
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
