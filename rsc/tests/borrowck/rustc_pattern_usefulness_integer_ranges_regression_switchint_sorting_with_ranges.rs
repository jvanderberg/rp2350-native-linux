//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/pattern/usefulness/integer-ranges/regression-switchint-sorting-with-ranges.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
//
// Regression test for match lowering to MIR: when gathering candidates, by the time we get to the
// range we know the range will only match on the failure case of the switchint. Hence we mustn't
// add the `1` to the switchint or the range would be incorrectly sorted.
#![allow(unreachable_patterns)]
fn main() {
    match 1 {
        10 => unreachable!(),
        0..=5 => {}
        1 => unreachable!(),
        _ => unreachable!(),
    }
}
