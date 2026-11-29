//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/for-loop-while/for-loop-into-iterator.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Test that for loops can do what RFC #235 claims


fn main() {
    let mut v = vec![1];

    for x in &v {
        assert_eq!(x, &1);
    }

    for x in &mut v {
        assert_eq!(x, &mut 1);
    }

    for x in v {
        assert_eq!(x, 1);
    }
}
