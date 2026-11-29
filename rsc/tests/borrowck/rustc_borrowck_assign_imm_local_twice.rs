//@ milestone: M5
//@ expect: E0384
// From rustc's tests/ui/borrowck/assign-imm-local-twice.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
//! Check that we do not allow assigning twice to an immutable variable. This test also checks a
//! few pieces of borrowck diagnostics:
//!
//! - A multipart borrowck diagnostics that points out the first assignment to an immutable
//!   variable, alongside violating assignments that follow subsequently.
//! - A suggestion diagnostics to make the immutable binding mutable.


fn main() {
    let v: isize;
    v = 1;
    println!("v={}", v);
    v = 2;
    println!("v={}", v);
}
