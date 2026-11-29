//@ milestone: M5
//@ expect: E0373
// From rustc's tests/ui/lifetimes/unnamed-closure-doesnt-life-long-enough-issue-67634.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn main() {
    [0].iter().flat_map(|a| [0].iter().map(|_| &a));
}
