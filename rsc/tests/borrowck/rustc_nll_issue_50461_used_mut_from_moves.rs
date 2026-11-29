//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/nll/issue-50461-used-mut-from-moves.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![deny(unused_mut)]
#![allow(dead_code)]

struct Foo {
    pub value: i32
}

fn use_foo_mut(mut foo: Foo) {
    foo = foo;
    println!("{}", foo.value);
}

fn main() {
    use_foo_mut(Foo { value: 413 });
}
