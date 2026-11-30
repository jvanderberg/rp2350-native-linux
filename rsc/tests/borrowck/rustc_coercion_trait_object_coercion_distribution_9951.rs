//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/coercion/trait-object-coercion-distribution-9951.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// https://github.com/rust-lang/rust/issues/9951

#![allow(unused_variables)]

trait Bar {
  fn noop(&self);
}
impl Bar for u8 {
  fn noop(&self) {}
}

fn main() {
    let (a, b) = (&5u8 as &dyn Bar, &9u8 as &dyn Bar);
    let (c, d): (&dyn Bar, &dyn Bar) = (a, b);

    let (a, b) = (Box::new(5u8) as Box<dyn Bar>, Box::new(9u8) as Box<dyn Bar>);
    let (c, d): (&dyn Bar, &dyn Bar) = (&*a, &*b);

    let (c, d): (&dyn Bar, &dyn Bar) = (&5, &9);
}
