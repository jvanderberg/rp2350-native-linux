//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/lifetimes/trait-object-constructor-14821.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
//! Regression test for https://github.com/rust-lang/rust/issues/14821

#![allow(dead_code)]
#![allow(unused_variables)]
trait SomeTrait {}
struct Meow;
impl SomeTrait for Meow {}

struct Foo<'a> {
    x: &'a dyn SomeTrait,
    y: &'a dyn SomeTrait,
}

impl<'a> Foo<'a> {
    pub fn new<'b>(x: &'b dyn SomeTrait, y: &'b dyn SomeTrait) -> Foo<'b> { Foo { x: x, y: y } }
}

fn main() {
    let r = Meow;
    let s = Meow;
    let q = Foo::new(&r as &dyn SomeTrait, &s as &dyn SomeTrait);
}
