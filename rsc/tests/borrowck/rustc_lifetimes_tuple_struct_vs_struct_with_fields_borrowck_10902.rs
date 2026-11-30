//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/lifetimes/tuple-struct-vs-struct-with-fields-borrowck-10902.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
//! Regression test for https://github.com/rust-lang/rust/issues/10902

#![allow(dead_code)]

pub mod two_tuple {
    pub trait T { fn dummy(&self) { } }
    pub struct P<'a>(&'a (dyn T + 'a), &'a (dyn T + 'a));
    pub fn f<'a>(car: &'a dyn T, cdr: &'a dyn T) -> P<'a> {
        P(car, cdr)
    }
}

pub mod two_fields {
    pub trait T { fn dummy(&self) { } }
    pub struct P<'a> { car: &'a (dyn T + 'a), cdr: &'a (dyn T + 'a) }
    pub fn f<'a>(car: &'a dyn T, cdr: &'a dyn T) -> P<'a> {
        P{ car: car, cdr: cdr }
    }
}

fn main() {}
