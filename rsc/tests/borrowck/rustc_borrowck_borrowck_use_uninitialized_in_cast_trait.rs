//@ milestone: M5
//@ expect: E0381
// From rustc's tests/ui/borrowck/borrowck-use-uninitialized-in-cast-trait.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Variation on `borrowck-use-uninitialized-in-cast` in which we do a
// trait cast from an uninitialized source. Issue #20791.
#![allow(unused_variables, dead_code)]

trait Foo { fn dummy(&self) { } }
impl Foo for i32 { }

fn main() {
    let x: &i32;
    let y = x as *const dyn Foo;
}
