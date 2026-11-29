//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/structs-enums/issue-38002.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![allow(dead_code)]
// Check that constant ADTs are codegened OK, part k of N.

enum Bar {
    C
}

enum Foo {
    A {},
    B {
        y: usize,
        z: Bar
    },
}

const LIST: [(usize, Foo); 2] = [
    (51, Foo::B { y: 42, z: Bar::C }),
    (52, Foo::B { y: 45, z: Bar::C }),
];

pub fn main() {
    match LIST {
        [
            (51, Foo::B { y: 42, z: Bar::C }),
            (52, Foo::B { y: 45, z: Bar::C })
        ] => {}
        _ => {
            // I would want to print the enum here, but if
            // the discriminant is garbage this causes an
            // `unreachable` and silent process exit.
            panic!("trivial match failed")
        }
    }
}
