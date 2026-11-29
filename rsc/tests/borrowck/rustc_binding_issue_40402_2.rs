//@ milestone: M5
//@ expect: E0507
//@ known: E: Vec indexing lowered as built-in slice indexing (E0508), rustc's is the overloaded Index (E0507)
// From rustc's tests/ui/binding/issue-40402-2.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Check that we do suggest `(ref a, ref b)` here, since `a` and `b`
// are nested within a pattern
fn main() {
    let x = vec![(String::new(), String::new())];
    let (a, b) = x[0];
}
