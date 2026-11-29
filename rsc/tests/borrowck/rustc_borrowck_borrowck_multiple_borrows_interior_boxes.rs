//@ milestone: M5
//@ expect: accept
//@ known: H: derive(Clone) of Option<Box<Foo>> needs std-lite's `impl<T: Clone> Clone for Box<T>` (step 5)
// From rustc's tests/ui/borrowck/borrowck-multiple-borrows-interior-boxes.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![allow(dead_code)]
#![allow(unused_variables)]
// Test case from #39963.

#[derive(Clone)]
struct Foo(Option<Box<Foo>>, Option<Box<Foo>>);

fn test(f: &mut Foo) {
  match *f {
    Foo(Some(ref mut left), Some(ref mut right)) => match **left {
      Foo(Some(ref mut left), Some(ref mut right)) => panic!(),
      _ => panic!(),
    },
    _ => panic!(),
  }
}

fn main() {
}
