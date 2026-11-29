//! The host shim for rsc's std-only intrinsics (`std::intrinsics` under
//! rsc). Allocation goes through alloc's global allocator, with a table
//! of live blocks that catches double frees, size or align mismatches and
//! (through `live_blocks`) leaks.

use crate::fmt::Debug;

/// Host-only impls of core traits standing in for what rsc does itself.
#[path = "impls.rs"]
mod impls;
use alloc::alloc::{alloc, dealloc, Layout};

pub fn size_of<T>() -> usize {
    core::mem::size_of::<T>()
}

pub fn align_of<T>() -> usize {
    core::mem::align_of::<T>()
}

pub fn forget<T>(x: T) {
    core::mem::forget(x)
}

pub unsafe fn ptr_add<T>(p: *mut T, n: usize) -> *mut T {
    unsafe { p.add(n) }
}

pub unsafe fn ptr_read<T>(p: *const T) -> T {
    unsafe { core::ptr::read(p) }
}

pub unsafe fn ptr_write<T>(p: *mut T, v: T) {
    unsafe { core::ptr::write(p, v) }
}

pub unsafe fn slice_from_raw_parts<'a, T>(p: *const T, len: usize) -> &'a [T] {
    unsafe { core::slice::from_raw_parts(p, len) }
}

pub unsafe fn slice_from_raw_parts_mut<'a, T>(p: *mut T, len: usize) -> &'a mut [T] {
    unsafe { core::slice::from_raw_parts_mut(p, len) }
}

pub unsafe fn str_from_utf8_unchecked<'a>(b: &'a [u8]) -> &'a str {
    debug_assert!(core::str::from_utf8(b).is_ok());
    unsafe { core::str::from_utf8_unchecked(b) }
}

pub unsafe fn char_from_u32_unchecked(c: u32) -> char {
    core::char::from_u32(c).expect("char_from_u32_unchecked: not a char")
}

// ---- rs_alloc, rs_realloc, rs_dealloc (rsrt.h's semantics) ----

const MAX_LIVE: usize = 4096;
static mut LIVE: [(usize, usize, usize); MAX_LIVE] = [(0, 0, 0); MAX_LIVE];
static mut NLIVE: usize = 0;

fn track(p: *mut u8, size: usize, align: usize) {
    unsafe {
        let live = &mut *core::ptr::addr_of_mut!(LIVE);
        let n = &mut *core::ptr::addr_of_mut!(NLIVE);
        assert!(*n < MAX_LIVE, "rs_alloc shim: too many live blocks");
        live[*n] = (p as usize, size, align);
        *n += 1;
    }
}

fn untrack(p: *mut u8, size: usize, align: usize) {
    unsafe {
        let live = &mut *core::ptr::addr_of_mut!(LIVE);
        let n = &mut *core::ptr::addr_of_mut!(NLIVE);
        for i in 0..*n {
            if live[i].0 == p as usize {
                assert!(live[i].1 == size && live[i].2 == align, "rs_dealloc shim: size/align mismatch: {:?} freed as ({}, {})", live[i], size, align);
                live[i] = live[*n - 1];
                *n -= 1;
                return;
            }
        }
        panic!("rs_dealloc shim: {:p} ({} bytes) is not a live block", p, size);
    }
}

/// The number of live heap blocks (for the test runner's leak check).
pub fn live_blocks() -> usize {
    unsafe { *core::ptr::addr_of!(NLIVE) }
}

pub unsafe fn rs_alloc(size: usize, align: usize) -> *mut u8 {
    if size == 0 {
        return align as *mut u8;
    }
    let p = unsafe { alloc(Layout::from_size_align(size, align).unwrap()) };
    assert!(!p.is_null(), "rs_alloc shim: out of memory");
    unsafe { core::ptr::write_bytes(p, 0xA5, size) };
    track(p, size, align);
    p
}

pub unsafe fn rs_dealloc(p: *mut u8, size: usize, align: usize) {
    if size == 0 {
        return;
    }
    untrack(p, size, align);
    unsafe {
        core::ptr::write_bytes(p, 0xDD, size);
        dealloc(p, Layout::from_size_align(size, align).unwrap());
    }
}

pub unsafe fn rs_realloc(p: *mut u8, old_size: usize, align: usize, new_size: usize) -> *mut u8 {
    unsafe {
        let q = rs_alloc(new_size, align);
        let n = if old_size < new_size { old_size } else { new_size };
        core::ptr::copy_nonoverlapping(p, q, n);
        rs_dealloc(p, old_size, align);
        q
    }
}

// ---- panics: the caller's location, as rsrt.h's rs_panic_* ----

#[track_caller]
pub fn panic_str(msg: &str) -> ! {
    panic!("{}", msg)
}

#[track_caller]
pub fn panic_bounds(index: usize, len: usize) -> ! {
    panic!("index out of bounds: the len is {} but the index is {}", len, index)
}

#[track_caller]
pub fn panic_unwrap_none() -> ! {
    panic!("called `Option::unwrap()` on a `None` value")
}

#[track_caller]
pub fn panic_unwrap_err<E: Debug>(err: &E) -> ! {
    panic!("called `Result::unwrap()` on an `Err` value: {:?}", err)
}

#[track_caller]
pub fn panic_unwrap_err_ok<T: Debug>(ok: &T) -> ! {
    panic!("called `Result::unwrap_err()` on an `Ok` value: {:?}", ok)
}

#[track_caller]
pub fn panic_expect_err<E: Debug>(msg: &str, err: &E) -> ! {
    panic!("{}: {:?}", msg, err)
}
