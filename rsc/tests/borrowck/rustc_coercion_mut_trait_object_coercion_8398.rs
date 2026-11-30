//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/coercion/mut-trait-object-coercion-8398.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// https://github.com/rust-lang/rust/issues/8398
#![allow(dead_code)]

pub trait Writer {
    fn write(&mut self, b: &[u8]) -> Result<(), ()>;
}

fn foo(a: &mut dyn Writer) {
    a.write(&[]).unwrap();
}

pub fn main(){}
