//@ milestone: M5
//@ expect: E0505
// From rustc's tests/ui/borrowck/borrowck-unary-move.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn foo(x: Box<isize>) -> isize {
    let y = &*x;
    free(x);
    *y
}

fn free(_x: Box<isize>) {
}

fn main() {
}
