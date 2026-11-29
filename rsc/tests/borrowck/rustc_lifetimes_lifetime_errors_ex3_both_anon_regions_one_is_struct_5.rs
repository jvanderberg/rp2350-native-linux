//@ milestone: M5
//@ expect: reject
// From rustc's tests/ui/lifetimes/lifetime-errors/ex3-both-anon-regions-one-is-struct-5.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Regression test for #91831

struct Foo<'a>(&'a i32);

impl<'a> Foo<'a> {
    fn modify(&'a mut self) {}
}

fn bar(foo: &mut Foo) {
    foo.modify();
}

fn main() {}
