//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/regions/regions-free-region-outlives-static-outlives-free-region.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![allow(dead_code)]
// Test that we recognize that if you have
//
//     'a : 'static
//
// then
//
//     'a : 'b

#![warn(redundant_lifetimes)]

fn test<'a,'b>(x: &'a i32) -> &'b i32
    where 'a: 'static
{
    x
}

fn main() { }
