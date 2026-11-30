//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/traits/object/outlives-super-proj.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Make sure that we still deduce outlives bounds from supertrait projections
// and require them for well-formedness.

trait Trait {
    type Assoc;
}

trait Bar {
    type Assoc;
}

trait Foo<'a, T: 'a>: Bar<Assoc = &'a T> {

}

fn outlives<'a, T: 'a>() {}

fn implied_outlives<'a, T: Trait>(x: &dyn Foo<'a, T::Assoc>) {
    outlives::<'a, T::Assoc>();
}

fn main() {}
