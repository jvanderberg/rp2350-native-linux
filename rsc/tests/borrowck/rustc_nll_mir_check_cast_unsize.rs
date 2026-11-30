//@ milestone: M5
//@ expect: reject
// From rustc's tests/ui/nll/mir_check_cast_unsize.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![allow(dead_code)]

use std::fmt::Debug;

fn bar<'a>(x: &'a u32) -> &'static dyn Debug {
    x
}

fn main() {}
