//@ milestone: M5
//@ expect: E0381
// From rustc's tests/ui/borrowck/borrowck-init-plus-equal.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn test() {
    let mut v: isize;
    v = v + 1;
    v.clone();
}

fn main() {
}
