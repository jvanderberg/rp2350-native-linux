//@ milestone: M5
//@ expect: E0621
// From rustc's tests/ui/lifetimes/missing-lifetime-in-return.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
//! Regression test for https://github.com/rust-lang/rust/issues/3154

struct Thing<'a, Q:'a> {
    x: &'a Q
}

fn thing<'a,Q>(x: &Q) -> Thing<'a,Q> {
    Thing { x: x }
}

fn main() {
    thing(&());
}
