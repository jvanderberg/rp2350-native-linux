//@ milestone: M5
//@ expect: reject
// From rustc's tests/ui/borrowck/fn-ptr-lifetime-mismatch-with-impl-trait-arg.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Regression test for https://github.com/rust-lang/rust/issues/154350

fn func<'a>(f: impl FnOnce(fn(&'a i32)), x: fn(&'static i32)) {
    f(x);
}

fn main() {}
