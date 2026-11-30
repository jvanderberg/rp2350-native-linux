//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/lifetimes/rvalue-cleanup-shortcircuit.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
//! Test that cleanups for the RHS of shortcircuiting operators work.


#![allow(deref_nullptr)]

use std::env;

pub fn main() {
    let args: Vec<String> = env::args().collect();

    // Here, the rvalue `"signal".to_string()` requires cleanup. Older versions
    // of the code had a problem that the cleanup scope for this
    // expression was the end of the `if`, and as the `"signal".to_string()`
    // expression was never evaluated, we wound up trying to clean
    // uninitialized memory.

    if args.len() >= 2 && args[1] == "signal" {
        // Raise a segfault.
        unsafe {
            *std::ptr::null_mut::<isize>() = 0;
        }
    }
}
