//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/binding/match-pattern-simple.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![allow(dead_code)]



fn altsimple(f: isize) { match f { _x => () } }

pub fn main() { }
