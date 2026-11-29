//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/binding/match-enum-struct-0.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![allow(dead_code)]
// regression test for issue #5625


enum E {
    Foo{f : isize},
    Bar
}

pub fn main() {
    let e = E::Bar;
    match e {
        E::Foo{f: _f} => panic!(),
        _ => (),
    }
}
