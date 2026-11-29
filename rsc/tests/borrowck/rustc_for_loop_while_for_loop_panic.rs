//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/for-loop-while/for-loop-panic.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
pub fn main() { let x: Vec<isize> = Vec::new(); for _ in &x { panic!("moop"); } }
