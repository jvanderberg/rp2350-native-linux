//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/closures/nested-closure-call.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
//! regression test for https://github.com/rust-lang/rust/issues/24779
fn main() {
    assert_eq!((|| || 42)()(), 42);
}
