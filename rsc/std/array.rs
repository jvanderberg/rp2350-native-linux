//! `std::array`: G211's `from_fn`, and G152's `TryFromSliceError` (in
//! slice.rs) at core's path.

use super::intrinsics::{align_of, ptr_add, ptr_read, ptr_write, rs_alloc, rs_dealloc, size_of};
pub use super::slice::TryFromSliceError;

/// core's `array::from_fn`: `cb(i)` for i in 0..N, in order. The results
/// go to a scratch block (std-lite has no uninit array, as G158's `map`),
/// read out whole.
pub fn from_fn<T, const N: usize, F: FnMut(usize) -> T>(cb: F) -> [T; N] {
    let mut cb = cb;
    let (size, align) = (size_of::<[T; N]>(), align_of::<T>());
    let buf = unsafe { rs_alloc(size, align) } as *mut T;
    let n = size_of::<[u8; N]>();
    let mut i: usize = 0;
    while i < n {
        unsafe { ptr_write(ptr_add(buf, i), cb(i)) };
        i += 1;
    }
    let out = unsafe { ptr_read(buf as *const [T; N]) };
    unsafe { rs_dealloc(buf as *mut u8, size, align) };
    out
}
