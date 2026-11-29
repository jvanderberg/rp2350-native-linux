//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/binding/let-destruct-ref.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
pub fn main() {
    let x = 3_usize;
    let ref y = x;
    assert_eq!(x, *y);
}
