//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/binding/multi-let.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
pub fn main() {
    let x = 10;
    let y = x;
    assert_eq!(y, 10);
}
