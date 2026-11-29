//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/for-loop-while/auto-loop.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
pub fn main() {
    let mut sum = 0;
    let xs = vec![1, 2, 3, 4, 5];
    for x in &xs {
        sum += *x;
    }
    assert_eq!(sum, 15);
}
