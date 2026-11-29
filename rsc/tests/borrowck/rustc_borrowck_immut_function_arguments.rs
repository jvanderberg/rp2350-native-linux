//@ milestone: M5
//@ expect: E0594
// From rustc's tests/ui/borrowck/immut-function-arguments.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn f(y: Box<isize>) {
    *y = 5;
}

fn g() {
    let _frob = |q: Box<isize>| { *q = 2; };
}

fn main() {}
