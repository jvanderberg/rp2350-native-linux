//@ milestone: M5
//@ expect: reject
// From rustc's tests/ui/nll/issue-53040.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn main() {
    let mut v: Vec<()> = Vec::new();
    || &mut v;
}
