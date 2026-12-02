//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/binding/match-path.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![allow(dead_code)]
#![allow(non_camel_case_types)]



mod m1 {
    pub enum foo { foo1, foo2, }
}

fn bar(x: m1::foo) { match x { m1::foo::foo1 => { } m1::foo::foo2 => { } } }

pub fn main() { }
