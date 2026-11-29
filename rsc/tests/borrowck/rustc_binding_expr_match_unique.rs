//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/binding/expr-match-unique.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Tests for match as expressions resulting in boxed types
fn test_box() {
    let res: Box<_> = match true { true => { Box::new(100) }, _ => panic!() };
    assert_eq!(*res, 100);
}

pub fn main() { test_box(); }
