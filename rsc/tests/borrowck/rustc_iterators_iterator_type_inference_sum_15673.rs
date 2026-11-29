//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/iterators/iterator-type-inference-sum-15673.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// https://github.com/rust-lang/rust/issues/15673

fn main() {
    let x: [u64; 3] = [1, 2, 3];
    assert_eq!(6, (0..3).map(|i| x[i]).sum::<u64>());
}
