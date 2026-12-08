// SPDX-License-Identifier: MIT
//! The heap, counted: on the board the whole process has 4 MiB (stack,
//! data and heap together), so what the server holds is worth knowing.
//! `mem` on stdin prints it.

#[cfg(target_os = "linux")]
use dlmalloc::GlobalDlmalloc as System;
#[cfg(not(target_os = "linux"))]
use std::alloc::System;
use std::alloc::{GlobalAlloc, Layout};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

pub struct Counting;

static IN_USE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

/// An allocation that fails is tried again for a while before the server
/// gives up (Rust ends a process whose allocation fails): on the board the
/// kernel makes room by swapping idle processes out to the SD card, which
/// takes a moment (its own wait gives up after 3 s).
const RETRY_FOR_MS: u32 = 4000;
const RETRY_STEP_MS: u32 = 50;

fn retry<F: FnMut() -> *mut u8>(mut f: F) -> *mut u8 {
    let mut p = f();
    let mut waited = 0;
    while p.is_null() && waited < RETRY_FOR_MS {
        // sleeping allocates nothing
        std::thread::sleep(std::time::Duration::from_millis(RETRY_STEP_MS as u64));
        waited += RETRY_STEP_MS;
        p = f();
    }
    p
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let p = retry(|| System.alloc(l));
        if !p.is_null() {
            let n = IN_USE.fetch_add(l.size(), Relaxed) + l.size();
            PEAK.fetch_max(n, Relaxed);
        }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        System.dealloc(p, l);
        IN_USE.fetch_sub(l.size(), Relaxed);
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, new: usize) -> *mut u8 {
        let q = retry(|| System.realloc(p, l, new));
        if !q.is_null() {
            if new >= l.size() {
                let n = IN_USE.fetch_add(new - l.size(), Relaxed) + new - l.size();
                PEAK.fetch_max(n, Relaxed);
            } else {
                IN_USE.fetch_sub(l.size() - new, Relaxed);
            }
        }
        q
    }
}

/// Bytes allocated now, and at most so far.
pub fn usage() -> (usize, usize) {
    (IN_USE.load(Relaxed), PEAK.load(Relaxed))
}
