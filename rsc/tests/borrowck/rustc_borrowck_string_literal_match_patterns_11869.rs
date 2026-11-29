//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/borrowck/string-literal-match-patterns-11869.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
//! Regression test for https://github.com/rust-lang/rust/issues/11869

#![allow(dead_code)]

struct A {
    a: String
}

fn borrow<'a>(binding: &'a A) -> &'a str {
    match &*binding.a {
        "in" => "in_",
        "ref" => "ref_",
        ident => ident
    }
}

fn main() {}
