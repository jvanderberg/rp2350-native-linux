//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/binding/match-vec-rvalue.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Tests that matching rvalues with drops does not crash.



pub fn main() {
    match vec![1, 2, 3] {
        x => {
            assert_eq!(x.len(), 3);
            assert_eq!(x[0], 1);
            assert_eq!(x[1], 2);
            assert_eq!(x[2], 3);
        }
    }
}
