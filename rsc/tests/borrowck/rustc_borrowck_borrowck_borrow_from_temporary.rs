//@ milestone: M5
//@ expect: E0515
// From rustc's tests/ui/borrowck/borrowck-borrow-from-temporary.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Test lifetimes are linked properly when we take reference
// to interior.

fn id<T>(x: T) -> T { x }

struct Foo(isize);

fn foo<'a>() -> &'a isize {
    let &Foo(ref x) = &id(Foo(3));
    x
}

pub fn main() {
}
