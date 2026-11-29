//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/closures/semistatement-in-lambda.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![allow(unused_must_use)]

pub fn main() {
    // Test that lambdas behave as unary expressions with block-like expressions
    -if true { 1 } else { 2 } * 3;
    || if true { 1 } else { 2 } * 3;

    // The following is invalid and parses as `if true { 1 } else { 2 }; *3`
    // if true { 1 } else { 2 } * 3
}
