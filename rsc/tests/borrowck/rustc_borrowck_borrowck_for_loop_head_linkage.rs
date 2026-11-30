//@ milestone: M5
//@ expect: E0502
// From rustc's tests/ui/borrowck/borrowck-for-loop-head-linkage.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
use std::iter::repeat;

fn main() {
    let mut vector = vec![1, 2];
    for &x in &vector {
        let cap = vector.capacity();
        vector.extend(repeat(0));
        vector[1] = 5;
    }
}
