//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/binding/pattern-in-closure.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![allow(non_shorthand_field_patterns)]

struct Foo {
    x: isize,
    y: isize
}

pub fn main() {
    let f = |(x, _): (isize, isize)| println!("{}", x + 1);
    let g = |Foo { x: x, y: _y }: Foo| println!("{}", x + 1);
    f((2, 3));
    g(Foo { x: 1, y: 2 });
}
