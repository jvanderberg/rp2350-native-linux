//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/regions/regions-bot.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![allow(dead_code)]
// A very limited test of the "bottom" region


fn produce_static<T>() -> &'static T { panic!(); }

fn foo<T>(_x: &T) -> &usize { produce_static() }

pub fn main() {
}
