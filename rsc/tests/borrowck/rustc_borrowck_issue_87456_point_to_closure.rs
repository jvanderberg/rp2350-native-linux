//@ milestone: M5
//@ expect: E0507
// From rustc's tests/ui/borrowck/issue-87456-point-to-closure.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Regression test for #87456.

fn take_mut(_val: impl FnMut()) {}

fn main() {
    let val = String::new();
    take_mut(|| {
        let _foo: String = val;
    })
}
