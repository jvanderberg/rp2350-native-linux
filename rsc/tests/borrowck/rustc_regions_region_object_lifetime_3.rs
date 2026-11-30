//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/regions/region-object-lifetime-3.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Various tests related to testing how region inference works
// with respect to the object receivers.

#![allow(warnings)]

trait Foo {
    fn borrowed<'a>(&'a self) -> &'a ();
}

// Borrowed receiver with two distinct lifetimes, but we know that
// 'b:'a, hence &'a () is permitted.
fn borrowed_receiver_related_lifetimes<'a,'b>(x: &'a (dyn Foo+'b)) -> &'a () {
    x.borrowed()
}


fn main() {}
