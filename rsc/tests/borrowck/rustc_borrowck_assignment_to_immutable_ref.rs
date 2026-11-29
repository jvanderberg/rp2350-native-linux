//@ milestone: M5
//@ expect: E0594
// From rustc's tests/ui/borrowck/assignment-to-immutable-ref.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
//! Regression test for issue <https://github.com/rust-lang/rust/issues/51515>
//! Test that assigning through an immutable reference (`&`) correctly yields
//! an assignment error (E0594) and suggests using a mutable reference.

fn main() {
    let foo = &16;
    *foo = 32;
    let bar = foo;
    *bar = 64;
}
