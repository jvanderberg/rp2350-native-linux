//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/closures/call-fnmut-trait-object-via-ref-mut.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
//! Regression test for https://github.com/rust-lang/rust/issues/32389

fn foo<T>() -> T { loop {} }

fn test() {
    let ref mut a: &mut dyn FnMut((i8,), i16) = foo();
    a((0,), 0);
}

fn main() {
    let _ = test;
}
