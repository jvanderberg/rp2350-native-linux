//@ milestone: M6
//@ expect: E0594,E0596
//@ known: borrowck: E0596 for E0594 (a capture the body assigns; the creator sees only its &mut)
// From rustc's tests/ui/unboxed-closures/unboxed-closure-immutable-capture.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Test that even unboxed closures that are capable of mutating their
// environment cannot mutate captured variables that have not been
// declared mutable (#18335)

fn set(x: &mut usize) { *x = 0; }

fn main() {
    let x = 0;
    move || x = 1;
    move || set(&mut x);
    move || x = 1;
    move || set(&mut x);
    || x = 1;
    || set(&mut x);
    || x = 1;
    || set(&mut x);
}
