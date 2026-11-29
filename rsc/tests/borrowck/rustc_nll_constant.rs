//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/nll/constant.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Test that MIR borrowck and NLL analysis can handle constants of
// arbitrary types without ICEs.


const HI: &str = "hi";

fn main() {
    assert_eq!(HI, "hi");
}
