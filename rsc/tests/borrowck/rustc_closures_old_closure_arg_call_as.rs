//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/closures/old-closure-arg-call-as.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![allow(non_snake_case)]

fn asBlock<F>(f: F) -> usize where F: FnOnce() -> usize {
   return f();
}

pub fn main() {
   let x = asBlock(|| 22);
   assert_eq!(x, 22);
}
