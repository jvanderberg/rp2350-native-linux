//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/closures/explicit-return-in-closure-and-outer-fn.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
//! Regression test for https://github.com/rust-lang/rust/issues/22346

#![allow(dead_code)]

// This used to cause an ICE because the retslot for the "return" had the wrong type
fn testcase<'a>() -> Box<dyn Iterator<Item=usize> + 'a> {
    return Box::new((0..3).map(|i| { return i; }));
}

fn main() {
}
