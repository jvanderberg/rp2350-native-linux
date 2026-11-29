//@ milestone: M5
//@ expect: E0381
// From rustc's tests/ui/pattern/uninit-trivial.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Regression test for the semantic changes in
// <https://github.com/rust-lang/rust/pull/139042>.

fn main() {
    let x;
    let (0 | _) = x;
}
