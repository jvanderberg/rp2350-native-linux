//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/regions/regions-expl-self.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![allow(dead_code)]
// Test that you can insert an explicit lifetime in explicit self.


struct Foo {
    f: usize
}

impl Foo {
    pub fn foo<'a>(&'a self) {}
}

pub fn main() {}
