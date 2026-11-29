//! `Box<T>`: one pointer to a heap `T` (`T: Sized`; no `?Sized` in M5).
//! `*b`, `b.field` and method autoderef go through the compiler's lang
//! Deref, which is `deref`/`deref_mut` here. Moving out with `let x = *b;`
//! is not supported in M5.

use super::intrinsics::{align_of, forget, ptr_read, ptr_write, rs_alloc, rs_dealloc, size_of};
use super::mem::drop;
use super::clone::Clone;
use super::cmp::PartialEq;

pub struct Box<T> {
    ptr: *mut T,
}

impl<T> Box<T> {
    pub fn new(x: T) -> Box<T> {
        unsafe {
            let ptr = rs_alloc(size_of::<T>(), align_of::<T>()) as *mut T;
            ptr_write(ptr, x);
            Box { ptr }
        }
    }

    /// Deref.
    pub fn deref(&self) -> &T {
        unsafe { &*self.ptr }
    }

    /// DerefMut.
    pub fn deref_mut(&mut self) -> &mut T {
        unsafe { &mut *self.ptr }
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

impl<T> Drop for Box<T> {
    fn drop(&mut self) {
        unsafe {
            drop(ptr_read(self.ptr as *const T));
            rs_dealloc(self.ptr as *mut u8, size_of::<T>(), align_of::<T>());
        }
    }
}

impl<T: Clone> Clone for Box<T> {
    fn clone(&self) -> Box<T> {
        Box::new(Box::deref(self).clone())
    }
}

impl<T: PartialEq> PartialEq for Box<T> {
    fn eq(&self, other: &Box<T>) -> bool {
        PartialEq::eq(Box::deref(self), Box::deref(other))
    }
}

// `impl<T: Eq> Eq for Box<T> {}` waits for rsc: its supertrait check of a
// generic impl rejects it (E0277), rustc doesn't.
