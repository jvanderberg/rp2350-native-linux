//@ milestone: M5
//@ expect: E0382
// From rustc's tests/ui/nll/issue-51512.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn main() {
    let range = 0..1;
    let r = range;
    let x = range.start;
}
