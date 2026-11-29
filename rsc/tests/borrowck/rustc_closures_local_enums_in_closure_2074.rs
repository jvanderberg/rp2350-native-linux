//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/closures/local-enums-in-closure-2074.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
//! Regression test for https://github.com/rust-lang/rust/issues/2074


#![allow(non_camel_case_types)]

pub fn main() {
    let one = || {
        enum r {
            a,
        }
        r::a as usize
    };
    let two = || {
        enum r {
            a,
        }
        r::a as usize
    };
    one();
    two();
}
