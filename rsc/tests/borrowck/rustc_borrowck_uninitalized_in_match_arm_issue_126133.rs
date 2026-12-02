//@ milestone: M5
//@ expect: E0381
// From rustc's tests/ui/borrowck/uninitalized-in-match-arm-issue-126133.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
enum E {
    A,
    B,
    C,
}

fn foo(e: E) {
    let bar;

    match e {
        E::A if true => return,
        E::A => return,
        E::B => {}
        E::C => {
            bar = 5;
        }
    }

    let _baz = bar;
}

fn main() {}
