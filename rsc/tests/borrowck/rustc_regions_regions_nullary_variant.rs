//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/regions/regions-nullary-variant.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![allow(dead_code)]
#![allow(non_camel_case_types)]


enum roption<'a> {
    a, b(&'a usize)
}

fn mk(cond: bool, ptr: &usize) -> roption<'_> {
    if cond {roption::a} else {roption::b(ptr)}
}

pub fn main() {}
