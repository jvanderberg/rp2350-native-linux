//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/closures/unused-closure-ice-16256.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
//! Regression test for https://github.com/rust-lang/rust/issues/16256


fn main() {
    let mut buf = Vec::new();
    |c: u8| buf.push(c);
}
