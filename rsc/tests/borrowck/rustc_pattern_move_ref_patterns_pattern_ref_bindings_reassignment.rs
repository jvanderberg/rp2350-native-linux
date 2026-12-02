//@ milestone: M5
//@ expect: E0384
// From rustc's tests/ui/pattern/move-ref-patterns/pattern-ref-bindings-reassignment.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
//! Tests how we behave when the user attempts to mutate an immutable
//! binding that was introduced by either `ref` or `ref mut`
//! patterns.
//!
//! Such bindings cannot be made mutable via the mere addition of the
//! `mut` keyword, and thus we want to check that the compiler does not
//! suggest doing so.

fn main() {
    let (mut one_two, mut three_four) = ((1, 2), (3, 4));

    // Bind via pattern:
    // - `a` as immutable reference (`ref`)
    // - `b` as mutable reference (`ref mut`)
    let &mut (ref a, ref mut b) = &mut one_two;

    // Attempt to reassign immutable `ref`-bound variable
    a = &three_four.0;

    // Attempt to reassign mutable `ref mut`-bound variable
    b = &mut three_four.1;
}
