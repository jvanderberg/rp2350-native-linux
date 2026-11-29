//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/lifetimes/struct-lifetime-inference-15735.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
//! Regression test for https://github.com/rust-lang/rust/issues/15735

#![allow(dead_code)]
struct A<'a> {
    a: &'a i32,
    b: &'a i32,
}

impl <'a> A<'a> {
    fn foo<'b>(&'b self) {
        A {
            a: self.a,
            b: self.b,
        };
    }
}

fn main() { }
