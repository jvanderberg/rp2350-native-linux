//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/moves/move-2.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![allow(dead_code)]

struct X { x: isize, y: isize, z: isize }

pub fn main() { let x: Box<_> = Box::new(X {x: 1, y: 2, z: 3}); let y = x; assert_eq!(y.y, 2); }
