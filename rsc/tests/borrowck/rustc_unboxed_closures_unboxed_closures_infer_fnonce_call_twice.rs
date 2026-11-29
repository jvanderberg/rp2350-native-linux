//@ milestone: M6
//@ expect: E0382
// From rustc's tests/ui/unboxed-closures/unboxed-closures-infer-fnonce-call-twice.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Test that we are able to infer a suitable kind for this closure
// that is just called (`FnMut`).

use std::mem;

fn main() {
    let mut counter: Vec<i32> = Vec::new();
    let tick = || mem::drop(counter);
    tick();
    tick();
}
