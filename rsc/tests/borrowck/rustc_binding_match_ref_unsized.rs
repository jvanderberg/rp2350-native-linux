//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/binding/match-ref-unsized.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Binding unsized expressions to ref patterns

pub fn main() {
    let ref a = *"abcdef";
    assert_eq!(a, "abcdef");

    match *"12345" {
        ref b => { assert_eq!(b, "12345") }
    }
}
