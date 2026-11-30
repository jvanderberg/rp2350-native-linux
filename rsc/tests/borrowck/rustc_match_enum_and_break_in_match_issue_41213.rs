//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/match/enum-and-break-in-match-issue-41213.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![allow(dead_code)]
enum A {
    A1,
    A2,
    A3,
}

enum B {
    B1(String, String),
    B2(String, String),
}

fn main() {
    let a = A::A1;
    loop {
        let _ctor = match a {
            A::A3 => break,
            A::A1 => B::B1,
            A::A2 => B::B2,
        };
        break;
    }
}
