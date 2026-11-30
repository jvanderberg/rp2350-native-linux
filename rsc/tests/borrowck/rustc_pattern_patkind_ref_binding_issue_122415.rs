//@ milestone: M5
//@ expect: E0596
// From rustc's tests/ui/pattern/patkind-ref-binding-issue-122415.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![allow(dead_code)]

fn mutate(_y: &mut i32) {}

fn foo(&x: &i32) {
    mutate(&mut x);
}

fn main() {}
