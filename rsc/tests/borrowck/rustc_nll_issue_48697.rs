//@ milestone: M5
//@ expect: E0515
// From rustc's tests/ui/nll/issue-48697.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Regression test for #48697

fn foo(x: &i32) -> &i32 {
    let z = 4;
    let f = &|y| y;
    let k = f(&z);
    f(x)
}

fn main() {}
