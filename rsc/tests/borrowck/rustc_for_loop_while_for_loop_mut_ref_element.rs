//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/for-loop-while/for-loop-mut-ref-element.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Tests that for loops can bind elements as mutable references

fn main() {
    for ref mut _a in std::iter::once(true) {}
}
