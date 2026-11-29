//@ milestone: M5
//@ expect: E0596
// From rustc's tests/ui/borrowck/reborrow-in-match-suggest-deref.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Regression test for #81059.
// edition:2024

#![allow(unused)]

fn test(outer: &mut Option<i32>) {
    match (&mut outer, 23) {
        (Some(inner), _) => {
            *inner = 17;
        }
        _ => {
            *outer = Some(2);
        }
    }
}

fn main() {}
