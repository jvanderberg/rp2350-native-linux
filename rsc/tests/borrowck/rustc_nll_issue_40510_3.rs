//@ milestone: M5
//@ expect: reject
// From rustc's tests/ui/nll/issue-40510-3.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![allow(unused)]

fn f() {
    let mut x: Vec<()> = Vec::new();

    || {
        || {
            x.push(())
        }
    };
}

fn main() {}
