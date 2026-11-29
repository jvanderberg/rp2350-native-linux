//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/structs-enums/compare-generic-enums.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![allow(non_camel_case_types)]


type an_int = isize;

fn cmp(x: Option<an_int>, y: Option<isize>) -> bool {
    x == y
}

pub fn main() {
    assert!(!cmp(Some(3), None));
    assert!(!cmp(Some(3), Some(4)));
    assert!(cmp(Some(3), Some(3)));
    assert!(cmp(None, None));
}
