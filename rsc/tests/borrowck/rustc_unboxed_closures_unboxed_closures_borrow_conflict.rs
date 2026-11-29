//@ milestone: M6
//@ expect: E0503
// From rustc's tests/ui/unboxed-closures/unboxed-closures-borrow-conflict.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Test that an unboxed closure that mutates a free variable will
// cause borrow conflicts.



fn main() {
    let mut x = 0;
    let f = || x += 1;
    let _y = x;
    f;
}
