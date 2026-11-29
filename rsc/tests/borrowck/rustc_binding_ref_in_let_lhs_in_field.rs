//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/binding/ref-in-let-lhs-in-field.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
//! Regression test for <https://github.com/rust-lang/rust/issues/3874>
#![allow(dead_code)]

enum PureCounter { PureCounterVariant(usize) }

fn each<F>(thing: PureCounter, blk: F) where F: FnOnce(&usize) {
    let PureCounter::PureCounterVariant(ref x) = thing;
    blk(x);
}

pub fn main() {}
