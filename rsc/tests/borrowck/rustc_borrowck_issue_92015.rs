//@ milestone: M5
//@ expect: E0594
// From rustc's tests/ui/borrowck/issue-92015.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Regression test for #92105.
// ICE when mutating immutable reference from last statement of a block.

fn main() {
    let foo = Some(&0).unwrap();
    *foo = 1;
}
