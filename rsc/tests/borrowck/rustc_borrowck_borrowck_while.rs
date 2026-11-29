//@ milestone: M5
//@ expect: E0381
// From rustc's tests/ui/borrowck/borrowck-while.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn f() -> isize {
    let mut x: isize;
    while 1 == 1 { x = 10; }
    return x;
}

fn main() { f(); }
