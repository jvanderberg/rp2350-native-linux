//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/nll/promoted-liveness.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Test that promoted that have larger mir bodies than their containing function
// don't cause an ICE.


fn main() {
    &["0", "1", "2", "3", "4", "5", "6", "7"];
}
