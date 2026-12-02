//@ milestone: M5
//@ expect: E0507
// From rustc's tests/ui/borrowck/issue-54597-reject-move-out-of-borrow-via-pat.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![allow(dead_code)]

#[derive(Debug)]
struct Value;
impl Value {
    fn as_array(&self) -> Option<&Vec<Value>> {
        None
    }
}

fn foo(val: Value) {
    let _reviewers_original: Vec<Value> = match val.as_array() {
        Some(array) => {
            *array
        }
        None => vec![]
    };
}

fn main() { }
