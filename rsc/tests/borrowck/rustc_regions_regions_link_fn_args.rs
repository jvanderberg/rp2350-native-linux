//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/regions/regions-link-fn-args.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Test that region inference correctly links up the regions when a
// `ref` borrow occurs inside a fn argument.


#![allow(dead_code)]

fn with<'a, F>(_: F) where F: FnOnce(&'a Vec<isize>) -> &'a Vec<isize> { }

fn foo() {
    with(|&ref ints| ints);
}

fn main() { }
