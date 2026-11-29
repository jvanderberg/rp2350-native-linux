//@ milestone: M5
//@ expect: E0507
// From rustc's tests/ui/borrowck/borrowck-move-from-unsafe-ptr.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
unsafe fn foo(x: *const Box<isize>) -> Box<isize> {
    let y = *x;
    return y;
}

fn main() {
}
