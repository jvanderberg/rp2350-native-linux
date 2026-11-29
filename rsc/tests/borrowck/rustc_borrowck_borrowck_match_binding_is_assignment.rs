//@ milestone: M5
//@ expect: E0384
// From rustc's tests/ui/borrowck/borrowck-match-binding-is-assignment.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Test that immutable pattern bindings cannot be reassigned.

enum E {
    Foo(isize)
}

struct S {
    bar: isize,
}

pub fn main() {
    match 1 {
        x => {
            x += 1;
        }
    }

    match E::Foo(1) {
        E::Foo(x) => {
            x += 1;
        }
    }

    match (S { bar: 1 }) {
        S { bar: x } => {
            x += 1;
        }
    }

    match (1,) {
        (x,) => {
            x += 1;
        }
    }

    match [1,2,3] {
        [x,_,_] => {
            x += 1;
        }
    }
}
