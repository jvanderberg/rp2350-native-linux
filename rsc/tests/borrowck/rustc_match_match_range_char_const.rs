//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/match/match-range-char-const.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
//! Regression test for https://github.com/rust-lang/rust/issues/18464
#![deny(dead_code)]

const LOW_RANGE: char = '0';
const HIGH_RANGE: char = '9';

fn main() {
    match '5' {
        LOW_RANGE..=HIGH_RANGE => (),
        _ => (),
    };
}
