//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/iterators/iter-cloned-type-inference.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Test to see that the element type of .cloned() can be inferred
// properly. Previously this would fail to deduce the type of `sum`.

fn square_sum(v: &[i64]) -> i64 {
    let sum: i64 = v.iter().cloned().sum();
    sum * sum
}

fn main() {
    assert_eq!(36, square_sum(&[1,2,3]));
}
