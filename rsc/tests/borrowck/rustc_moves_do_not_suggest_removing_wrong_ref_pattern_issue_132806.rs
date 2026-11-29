//@ milestone: M5
//@ expect: E0507
// From rustc's tests/ui/moves/do-not-suggest-removing-wrong-ref-pattern-issue-132806.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
//! diagnostic test for #132806: make sure the suggestion to bind by-reference in patterns doesn't
//! erroneously remove the wrong `&`

use std::collections::HashMap;

fn main() {
    let _ = HashMap::<String, i32>::new().iter().filter(|&(&_k, &_v)| { true });
}
