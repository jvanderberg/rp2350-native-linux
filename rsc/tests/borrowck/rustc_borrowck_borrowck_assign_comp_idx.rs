//@ milestone: M5
//@ expect: E0502
// From rustc's tests/ui/borrowck/borrowck-assign-comp-idx.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
struct Point {
    x: isize,
    y: isize,
}

fn a() {
    let mut p = vec![1];

    // Create an immutable pointer into p's contents:
    let q: &isize = &p[0];

    p[0] = 5;

    println!("{}", *q);
}

fn borrow<F>(_x: &[isize], _f: F) where F: FnOnce() {}

fn b() {
    // here we alias the mutable vector into an imm slice and try to
    // modify the original:

    let mut p = vec![1];

    borrow(
        &p,
        || p[0] = 5);
}

fn c() {
    // Legal because the scope of the borrow does not include the
    // modification:
    let mut p = vec![1];
    borrow(&p, ||{});
    p[0] = 5;
}

fn main() {
}
