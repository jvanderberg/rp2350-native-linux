//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/lifetimes/dyn-trait-function-pointer-53419.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// https://github.com/rust-lang/rust/issues/53419

struct Foo {
    bar: dyn for<'r> Fn(usize, &'r dyn FnMut())
}

fn main() {
}
