//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/binding/borrowed-ptr-pattern-infallible.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
pub fn main() {
    let (&x, &y) = (&3, &'a');
    assert_eq!(x, 3);
    assert_eq!(y, 'a');
}
