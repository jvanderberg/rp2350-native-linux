//@ milestone: M5
//@ expect: E0596
// From rustc's tests/ui/borrowck/borrowck-closures-mut-of-imm.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Tests that two closures cannot simultaneously have mutable
// and immutable access to the variable. Issue #6801.

fn set(x: &mut isize) {
    *x = 4;
}

fn a(x: &isize) {
    let mut c1 = || set(&mut *x);
    let mut c2 = || set(&mut *x);
    c2(); c1();
}

fn main() {
}
