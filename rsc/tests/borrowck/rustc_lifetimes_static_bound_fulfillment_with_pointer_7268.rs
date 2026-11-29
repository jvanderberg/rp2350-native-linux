//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/lifetimes/static-bound-fulfillment-with-pointer-7268.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// https://github.com/rust-lang/rust/issues/7268
#![allow(dead_code)]

fn foo<T: 'static>(_: T) {}

fn bar<T>(x: &'static T) {
    foo(x);
}
fn main() {}
