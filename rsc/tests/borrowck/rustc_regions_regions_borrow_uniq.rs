//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/regions/regions-borrow-uniq.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn foo(x: &usize) -> usize {
    *x
}

pub fn main() {
    let p: Box<_> = Box::new(3);
    let r = foo(&*p);
    assert_eq!(r, 3);
}
