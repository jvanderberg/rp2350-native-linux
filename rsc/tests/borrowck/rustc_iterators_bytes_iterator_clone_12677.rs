//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/iterators/bytes-iterator-clone-12677.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
//! Regression test for https://github.com/rust-lang/rust/issues/12677


fn main() {
    let s = "Hello";
    let first = s.bytes();
    let second = first.clone();

    assert_eq!(first.collect::<Vec<u8>>(), second.collect::<Vec<u8>>())
}
