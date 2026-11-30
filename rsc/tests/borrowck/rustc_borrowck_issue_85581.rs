//@ milestone: M5
//@ expect: E0499
// From rustc's tests/ui/borrowck/issue-85581.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Regression test of #85581.
// Checks not to suggest to add `;` when the second mutable borrow
// is in the first's scope.

use std::collections::BinaryHeap;

fn foo(heap: &mut BinaryHeap<i32>) {
    match heap.peek_mut() {
        Some(_) => { heap.pop(); },
        None => (),
    }
}

fn main() {}
