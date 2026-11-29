//@ milestone: M5
//@ expect: E0507
// From rustc's tests/ui/borrowck/move-in-static-initializer-issue-38520.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Regression test for #38520. Check that moves of `Foo` are not
// permitted as `Foo` is not copy (even in a static/const
// initializer).

struct Foo(usize);

const fn get(x: Foo) -> usize {
    x.0
}

const X: Foo = Foo(22);
static Y: usize = get(*&X);
const Z: usize = get(*&X);

fn main() {
}
