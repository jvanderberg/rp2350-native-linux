//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/lifetimes/issue-104432-unused-lifetimes-in-expansion.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![deny(unused_lifetimes)]
trait Trait2 {
    type As;
}

// we should not warn about an unused lifetime about code generated from this proc macro here
#[derive(Clone)]
struct ShimMethod4<T: Trait2 + 'static>(pub &'static dyn for<'s> Fn(&'s mut T::As));

pub fn main() {}
