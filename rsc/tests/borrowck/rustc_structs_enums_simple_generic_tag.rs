//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/structs-enums/simple-generic-tag.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![allow(dead_code)]
#![allow(non_camel_case_types)]




enum clam<T> { a(T), }

pub fn main() { }
