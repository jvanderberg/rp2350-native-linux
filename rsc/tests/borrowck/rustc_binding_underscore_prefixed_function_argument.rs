//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/binding/underscore-prefixed-function-argument.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
//! Test that argument names starting with `_` are usable.


fn good(_a: &isize) {}

fn called<F>(_f: F)
where
    F: FnOnce(&isize),
{
}

pub fn main() {
    called(good);
}
