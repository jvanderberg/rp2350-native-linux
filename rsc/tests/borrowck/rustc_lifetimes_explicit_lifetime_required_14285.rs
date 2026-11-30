//@ milestone: M5
//@ expect: E0621
// From rustc's tests/ui/lifetimes/explicit-lifetime-required-14285.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
//! Regression test for https://github.com/rust-lang/rust/issues/14285

trait Foo {
    fn dummy(&self) { }
}

struct A;

impl Foo for A {}

struct B<'a>(&'a (dyn Foo + 'a));

fn foo<'a>(a: &dyn Foo) -> B<'a> {
    B(a)
}

fn main() {
    let _test = foo(&A);
}
