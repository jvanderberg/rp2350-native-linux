//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/binding/inconsistent-lifetime-mismatch.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![allow(dead_code)]

fn foo(_: &[&str]) {}

fn bad(a: &str, b: &str) {
    foo(&[a, b]);
}

fn good(a: &str, b: &str) {
    foo(&[a, b]);
}

fn main() {}
