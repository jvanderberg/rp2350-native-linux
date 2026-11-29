//@ milestone: M5
//@ expect: E0596
// From rustc's tests/ui/borrowck/cannot-borrow-index-of-hashmap-in-for.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
//! Regression test for https://github.com/rust-lang/rust/issues/41726
use std::collections::HashMap;
fn main() {
    let things: HashMap<String, Vec<String>> = HashMap::new();
    for src in things.keys() {
        things[src.as_str()].sort();
    }
}
