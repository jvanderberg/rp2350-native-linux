//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/nll/issue-50716-1.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
//
// An additional regression test for the issue #50716 “NLL ignores lifetimes
// bounds derived from `Sized` requirements” that checks that the fixed compiler
// accepts this code fragment with both AST and MIR borrow checkers.
//

struct Qey<Q: ?Sized>(Q);

fn main() {}
