//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/moves/move-arg.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn test(foo: isize) { assert_eq!(foo, 10); }

pub fn main() { let x = 10; test(x); }
