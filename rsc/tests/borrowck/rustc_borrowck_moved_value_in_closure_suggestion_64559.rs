//@ milestone: M5
//@ expect: E0382
// From rustc's tests/ui/borrowck/moved-value-in-closure-suggestion-64559.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// https://github.com/rust-lang/rust/issues/64559
fn main() {
    let orig = vec![true];
    for _val in orig {}
    let _closure = || orig;
}
