//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/binding/simple-generic-match.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![allow(non_camel_case_types)]


enum clam<T> { a(#[allow(dead_code)] T), }

pub fn main() { let c = clam::a(2); match c { clam::a::<isize>(_) => { } } }
