//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/nll/issue-50343.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![deny(unused_mut)]

fn main() {
    vec![42].iter().map(drop).count();
    vec![(42, 22)].iter().map(|(_x, _y)| ()).count();
}
