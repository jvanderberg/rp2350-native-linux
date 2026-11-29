//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/closures/pass-lifetime-fn-to-generic-fnonce.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
//! Regression test for https://github.com/rust-lang/rust/issues/19127

#![allow(unused_variables)]

fn foo<T, F: FnOnce(T) -> T>(f: F) {}
fn id<'a>(input: &'a u8) -> &'a u8 { input }

fn main() {
    foo(id);
}
