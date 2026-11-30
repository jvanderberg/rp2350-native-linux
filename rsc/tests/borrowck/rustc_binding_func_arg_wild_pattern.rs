//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/binding/func-arg-wild-pattern.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Test that we can compile code that uses a `_` in function argument
// patterns.


fn foo((x, _): (isize, isize)) -> isize {
    x
}

pub fn main() {
    assert_eq!(foo((22, 23)), 22);
}
