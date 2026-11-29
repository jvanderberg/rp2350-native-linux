//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/regions/regions-borrow-evec-fixed.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn foo(x: &[isize]) -> isize {
    x[0]
}

pub fn main() {
    let p = &[1,2,3,4,5];
    assert_eq!(foo(p), 1);
}
