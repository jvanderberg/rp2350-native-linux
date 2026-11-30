//@ milestone: M5
//@ expect: E0597
// From rustc's tests/ui/nll/user-annotations/promoted-annotation.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Test that type annotations are checked in promoted constants correctly.

fn foo<'a>() {
    let x = 0;
    let f = &drop::<&'a i32>;
    f(&x);
}

fn main() {}
