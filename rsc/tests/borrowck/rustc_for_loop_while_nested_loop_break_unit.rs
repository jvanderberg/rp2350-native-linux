//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/for-loop-while/nested-loop-break-unit.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
//! regression test for issue #2642
#![allow(dead_code)]

fn f() {
   let _x: usize = loop { loop { break; } };
}

pub fn main() {
}
