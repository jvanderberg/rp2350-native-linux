//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/match/issue-113012.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![allow(dead_code)]
struct Foo(());

const FOO: Foo = Foo(match 0 {
    0.. => (),
    _ => (),
});

fn main() {
}
