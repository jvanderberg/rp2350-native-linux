//@ milestone: M5
//@ expect: reject
// From rustc's tests/ui/lifetimes/lifetime-errors/ex1-return-one-existing-name-self-is-anon.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
struct Foo {
    field: i32,
}

impl Foo {
    fn foo<'a>(&self, x: &'a Foo) -> &'a Foo {

        if true { x } else { self }

    }
}

fn main() {}
