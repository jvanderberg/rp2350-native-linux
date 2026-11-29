//@ milestone: M5
//@ expect: E0508
// From rustc's tests/ui/borrowck/move-error-in-promoted-2.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Regression test for #70934

struct S;

fn foo() {
    &([S][0],);
}

fn main() {}
