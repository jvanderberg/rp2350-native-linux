//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/closures/destructure-newtype-closure.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
//! Regression test for https://github.com/rust-lang/rust/issues/20174

struct GradFn<F: Fn() -> usize>(F);

fn main() {
    let GradFn(x_squared) : GradFn<_> = GradFn(|| -> usize { 2 });
    let _  = x_squared();
}
