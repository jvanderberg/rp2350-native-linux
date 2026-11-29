//@ milestone: M5
//@ expect: E0506,E0594
// From rustc's tests/ui/nll/issue-57989.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Test for ICE from issue 57989

fn f(x: &i32) {
    let g = &x;
    *x = 0;
    g;
}

fn main() {}
