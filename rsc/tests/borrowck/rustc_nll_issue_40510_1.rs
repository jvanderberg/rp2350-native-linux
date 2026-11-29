//@ milestone: M5
//@ expect: reject
// From rustc's tests/ui/nll/issue-40510-1.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![allow(unused)]

fn f() {
    let mut x: Box<()> = Box::new(());

    || {
        &mut x
    };
}

fn main() {}
