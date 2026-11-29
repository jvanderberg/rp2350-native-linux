//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/nll/issue-40510-2.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![allow(unused)]

fn f() {
    let x: Box<()> = Box::new(());

    || {
        &x
    };
}


fn main() {}
