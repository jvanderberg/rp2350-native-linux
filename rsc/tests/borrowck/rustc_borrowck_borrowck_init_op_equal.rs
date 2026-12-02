//@ milestone: M5
//@ expect: E0381
// From rustc's tests/ui/borrowck/borrowck-init-op-equal.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn test() {
    let v: isize;
    v += 1;
    v.clone();
}

fn main() {
}
