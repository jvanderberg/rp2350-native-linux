//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/regions/regions-borrow-evec-uniq.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn foo(x: &[isize]) -> isize {
    x[0]
}

pub fn main() {
    let p = vec![1,2,3,4,5];
    let r = foo(&p);
    assert_eq!(r, 1);

    let p = vec![5,4,3,2,1];
    let r = foo(&p);
    assert_eq!(r, 5);
}
