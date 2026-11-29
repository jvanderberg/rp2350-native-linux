//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/closures/simple-capture-and-call.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
//! regression test for issue #1895

fn main() {
    let x = 1_usize;
    let y = || x;
    let _z = y();
}
