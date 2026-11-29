//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/for-loop-while/loop-scope.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
pub fn main() {
    let x = vec![10, 20, 30];
    let mut sum = 0;
    for x in &x { sum += *x; }
    assert_eq!(sum, 60);
}
