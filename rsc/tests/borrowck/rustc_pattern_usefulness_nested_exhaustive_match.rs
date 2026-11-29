//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/pattern/usefulness/nested-exhaustive-match.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![allow(dead_code)]

struct Foo { foo: bool, bar: Option<isize>, baz: isize }

pub fn main() {
    match (Foo{foo: true, bar: Some(10), baz: 20}) {
      Foo{foo: true, bar: Some(_), ..} => {}
      Foo{foo: false, bar: None, ..} => {}
      Foo{foo: true, bar: None, ..} => {}
      Foo{foo: false, bar: Some(_), ..} => {}
    }
}
