//@ milestone: M5
//@ expect: E0507
// From rustc's tests/ui/pattern/move-ref-patterns/move-ref-patterns-default-binding-modes-fixable.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![allow(unused_variables)]
fn main() {
    struct U;

    // A tuple is a "non-reference pattern".
    // A `mut` binding pattern resets the binding mode to by-value.

    let mut p = (U, U);
    let (a, mut b) = &mut p;
}
