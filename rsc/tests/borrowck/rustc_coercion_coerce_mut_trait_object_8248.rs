//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/coercion/coerce-mut-trait-object-8248.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// https://github.com/rust-lang/rust/issues/8248

trait A {
    fn dummy(&self) { }
}
struct B;
impl A for B {}

fn foo(_: &mut dyn A) {}

pub fn main() {
    let mut b = B;
    foo(&mut b as &mut dyn A);
}
