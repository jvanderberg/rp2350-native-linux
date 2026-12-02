//! `Box<T>`: one pointer to a heap `T` (`T: Sized`; no `?Sized` in M5).
//! `*b`, `b.field` and method autoderef are built in (`*b` is a deref of
//! the Box place itself, its `ptr`'s in codegen); the Deref/DerefMut impls
//! are for bounds and coercions. Moving out with `let x = *b;` (or a
//! field, `(*b).f`) frees the Box with `box_free` instead of dropping it.

use super::intrinsics::{align_of, forget, ptr_read, ptr_write, rs_alloc, rs_dealloc, size_of};
use super::mem::drop;
use super::clone::Clone;
use super::cmp::{Eq, Ord, Ordering, PartialEq, PartialOrd};
use super::ops::{Deref, DerefMut};

pub struct Box<T> {
    ptr: *mut T,
}

/// std's: a Box owns its value (its raw pointer isn't Send itself).
unsafe impl<T: Send> Send for Box<T> {}
unsafe impl<T: Sync> Sync for Box<T> {}

impl<T> Box<T> {
    pub fn new(x: T) -> Box<T> {
        unsafe {
            let ptr = rs_alloc(size_of::<T>(), align_of::<T>()) as *mut T;
            ptr_write(ptr, x);
            Box { ptr }
        }
    }

    pub fn into_raw(b: Box<T>) -> *mut T {
        let p = b.ptr;
        forget(b);
        p
    }

    pub unsafe fn from_raw(ptr: *mut T) -> Box<T> {
        Box { ptr }
    }
}

/// Frees a Box's allocation without dropping its contents: drop
/// elaboration calls it where a Box is dropped after its contents (or
/// part of them) were moved out (`Body.box_frees`, M5 step 5b), with the
/// Box's `ptr`.
pub unsafe fn box_free<T>(ptr: *mut T) {
    rs_dealloc(ptr as *mut u8, size_of::<T>(), align_of::<T>());
}

impl<T> Drop for Box<T> {
    fn drop(&mut self) {
        unsafe {
            drop(ptr_read(self.ptr as *const T));
            rs_dealloc(self.ptr as *mut u8, size_of::<T>(), align_of::<T>());
        }
    }
}

/// `*b` is built in (a place through the pointer), so these don't recurse;
/// they are what a `T: Deref` bound or a deref coercion calls.
impl<T> Deref for Box<T> {
    type Target = T;
    fn deref(&self) -> &T {
        unsafe { &*self.ptr }
    }
}

impl<T> DerefMut for Box<T> {
    fn deref_mut(&mut self) -> &mut T {
        unsafe { &mut *self.ptr }
    }
}

impl<T: Clone> Clone for Box<T> {
    fn clone(&self) -> Box<T> {
        Box::new((**self).clone())
    }
}

impl<T: PartialEq> PartialEq for Box<T> {
    fn eq(&self, other: &Box<T>) -> bool {
        PartialEq::eq(&**self, &**other)
    }
}

impl<T: Eq> Eq for Box<T> {}

/// As rustc's: each comparison is the contents' own.
impl<T: PartialOrd> PartialOrd for Box<T> {
    fn partial_cmp(&self, other: &Box<T>) -> Option<Ordering> {
        PartialOrd::partial_cmp(&**self, &**other)
    }
    fn lt(&self, other: &Box<T>) -> bool {
        PartialOrd::lt(&**self, &**other)
    }
    fn le(&self, other: &Box<T>) -> bool {
        PartialOrd::le(&**self, &**other)
    }
    fn gt(&self, other: &Box<T>) -> bool {
        PartialOrd::gt(&**self, &**other)
    }
    fn ge(&self, other: &Box<T>) -> bool {
        PartialOrd::ge(&**self, &**other)
    }
}

impl<T: Ord> Ord for Box<T> {
    fn cmp(&self, other: &Box<T>) -> Ordering {
        Ord::cmp(&**self, &**other)
    }
}

// ---- G70: AsRef and AsMut (alloc's for Box) ----

impl<T> super::convert::AsRef<T> for Box<T> {
    fn as_ref(&self) -> &T {
        &**self
    }
}

impl<T> super::convert::AsMut<T> for Box<T> {
    fn as_mut(&mut self) -> &mut T {
        &mut **self
    }
}
