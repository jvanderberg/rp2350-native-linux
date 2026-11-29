//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/closures/closure-with-fixed-size-array-param.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
//! Regression test for https://github.com/rust-lang/rust/issues/28181

fn bar<F>(f: F) -> usize where F: Fn([usize; 1]) -> usize { f([2]) }

fn main() {
    bar(|u| { u[0] });
}
