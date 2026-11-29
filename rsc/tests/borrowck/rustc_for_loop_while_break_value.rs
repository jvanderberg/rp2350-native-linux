//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/for-loop-while/break-value.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![allow(unreachable_code)]

fn int_id(x: isize) -> isize { return x; }

pub fn main() { loop { int_id(break); } }
