//@ milestone: M5
//@ expect: E0594
// From rustc's tests/ui/borrowck/issue-69789-iterator-mut-suggestion.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Regression test for #69789: rustc generated an invalid suggestion
// when `&` reference from `&mut` iterator is mutated.

fn main() {
    for item in &mut std::iter::empty::<&'static ()>() {
        *item = ();
    }
}
