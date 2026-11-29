//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/for-loop-while/while-let-scope.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// regression test for #40235
#![allow(unused_variables)]
fn foo() {}

fn main() {
    while let Some(foo) = Some(1) { break }
    foo();
}
