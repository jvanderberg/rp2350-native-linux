//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/regions/region-object-lifetime-1.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Various tests related to testing how region inference works
// with respect to the object receivers.

#![allow(warnings)]

trait Foo {
    fn borrowed<'a>(&'a self) -> &'a ();
}

// Here the receiver and return value all have the same lifetime,
// so no error results.
fn borrowed_receiver_same_lifetime<'a>(x: &'a dyn Foo) -> &'a () {
    x.borrowed()
}


fn main() {}
