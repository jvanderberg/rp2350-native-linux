//@ milestone: M5
//@ expect: E0381
// From rustc's tests/ui/borrowck/borrowck-use-in-index-lvalue.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#[allow(unused_mut)]
fn test() {
    let w: &mut [isize];
    w[5] = 0;

    let mut w: &mut [isize];
    w[5] = 0;
}

fn main() { test(); }
