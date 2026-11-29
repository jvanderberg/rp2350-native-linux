//@ milestone: M5
//@ expect: E0381
// From rustc's tests/ui/borrowck/borrowck-use-uninitialized-in-cast.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Check that we detect unused values that are cast to other things.
// The problem was specified to casting to `*`, as creating unsafe
// pointers was not being fully checked. Issue #20791.
#![allow(unused_variables)]

fn main() {
    let x: &i32;
    let y = x as *const i32;
}
