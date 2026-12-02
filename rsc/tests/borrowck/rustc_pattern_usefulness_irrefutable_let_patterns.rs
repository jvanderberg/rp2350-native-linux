//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/pattern/usefulness/irrefutable-let-patterns.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![allow(irrefutable_let_patterns)]

fn main() {
    if let _ = 5 {}

    while let _ = 5 {
        break;
    }
}
