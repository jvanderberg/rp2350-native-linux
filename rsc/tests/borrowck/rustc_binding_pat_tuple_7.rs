//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/binding/pat-tuple-7.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn main() {
    #[allow(unused_parens)]
    match 0 {
        (pat) => assert_eq!(pat, 0)
    }
}
