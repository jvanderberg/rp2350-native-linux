//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/pattern/unit-pattern-matching-in-function-argument-7519.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
/*
#7519 ICE pattern matching unit in function argument
https://github.com/rust-lang/rust/issues/7519
*/

fn foo(():()) { }

pub fn main() {
    foo(());
}
