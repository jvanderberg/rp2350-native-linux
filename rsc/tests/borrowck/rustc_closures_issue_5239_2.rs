//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/closures/issue-5239-2.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Regression test for issue #5239


pub fn main() {
    let _f = |ref x: isize| { *x };
    let foo = 10;
    assert_eq!(_f(foo), 10);
}
