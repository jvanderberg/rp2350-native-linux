//@ milestone: M5
//@ expect: E0594
// From rustc's tests/ui/nll/issue-46023.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn main() {
    let x = 0;

    (move || {
        x = 1;
    })()
}
