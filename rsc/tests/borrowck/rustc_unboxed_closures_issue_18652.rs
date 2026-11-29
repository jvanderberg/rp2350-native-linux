//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/unboxed-closures/issue-18652.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Tests multiple free variables being passed by value into an unboxed
// once closure as an optimization by codegen.  This used to hit an
// incorrect assert.

fn main() {
    let x = 2u8;
    let y = 3u8;
    assert_eq!((move || x + y)(), 5);
}
