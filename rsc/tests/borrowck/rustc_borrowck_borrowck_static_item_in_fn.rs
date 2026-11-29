//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/borrowck/borrowck-static-item-in-fn.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![allow(dead_code)]
// Regression test for issue #7740


pub fn main() {
    static A: &'static char = &'A';
}
