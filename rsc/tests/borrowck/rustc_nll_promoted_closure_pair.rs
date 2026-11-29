//@ milestone: M5
//@ expect: E0515
// From rustc's tests/ui/nll/promoted-closure-pair.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Check that we handle multiple closures in the same promoted constant.

fn foo() -> &'static i32 {
    let z = 0;
    let p = &(|y| y, |y| y);
    p.0(&z);
    p.1(&z)
}

fn main() {}
