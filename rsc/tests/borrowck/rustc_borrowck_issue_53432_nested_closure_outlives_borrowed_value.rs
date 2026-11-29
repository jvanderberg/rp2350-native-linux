//@ milestone: M5
//@ expect: reject
// From rustc's tests/ui/borrowck/issue-53432-nested-closure-outlives-borrowed-value.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn main() {
    let f = move || {};
    let _action = move || {
        || f() // The `nested` closure
    };
}
