//! `std::mem`.

use super::intrinsics::{ptr_read, ptr_write};
use super::default::Default;

pub use super::intrinsics::{align_of, align_of_val, forget, size_of, size_of_val};

pub fn drop<T>(_x: T) {}

pub fn replace<T>(dest: &mut T, src: T) -> T {
    unsafe {
        let p = dest as *mut T;
        let old = ptr_read(p as *const T);
        ptr_write(p, src);
        old
    }
}

/// core's: `replace(dest, T::default())`.
pub fn take<T: Default>(dest: &mut T) -> T {
    replace(dest, T::default())
}

pub fn swap<T>(x: &mut T, y: &mut T) {
    unsafe {
        let a = x as *mut T;
        let b = y as *mut T;
        let t = ptr_read(a as *const T);
        ptr_write(a, ptr_read(b as *const T));
        ptr_write(b, t);
    }
}
