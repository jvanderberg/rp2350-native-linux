//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/for-loop-while/while-flow-graph.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
pub fn main() { let x: isize = 10; while x == 10 && x == 11 { let _y = 0xf00_usize; } }
