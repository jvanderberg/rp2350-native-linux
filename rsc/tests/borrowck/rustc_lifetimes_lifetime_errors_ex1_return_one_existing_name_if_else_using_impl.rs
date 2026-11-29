//@ milestone: M5
//@ expect: reject
//@ known: borrowck: trait-impl E0621 (rustc gives none in a trait impl's method; FnDef doesn't say)
// From rustc's tests/ui/lifetimes/lifetime-errors/ex1-return-one-existing-name-if-else-using-impl.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
trait Foo {

    fn foo<'a>(x: &i32, y: &'a i32) -> &'a i32;

}

impl Foo for () {

    fn foo<'a>(x: &i32, y: &'a i32) -> &'a i32 {

        if x > y { x } else { y }

    }

}

fn main() {}
