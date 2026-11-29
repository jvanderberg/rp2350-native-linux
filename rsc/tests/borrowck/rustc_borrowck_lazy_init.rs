//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/borrowck/lazy-init.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![allow(unused_mut)]


fn foo(x: isize) { println!("{}", x); }

pub fn main() { let mut x: isize; if 1 > 2 { x = 12; } else { x = 10; } foo(x); }
