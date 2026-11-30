//@ milestone: M5
//@ expect: E0597
//@ known: borrowck: E0515 for E0597 (an `impl T` return: rustc blames the opaque type; rsc has the hidden type)
// From rustc's tests/ui/regions/do-not-suggest-adding-bound-to-opaque-type.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
pub trait T {}

struct S<'a>(&'a ());

impl<'a> T for S<'a> {}

fn foo() -> impl T {
    let x = ();
    S(&x)
}

fn main() {}
