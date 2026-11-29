//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/regions/regions-outlives-scalar.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Test that scalar values outlive all regions.
// Rule OutlivesScalar from RFC 1214.

#![allow(dead_code)]

struct Foo<'a> {
    x: &'a i32,
    y: &'static i32
}


fn main() { }
