//@ milestone: M6
//@ expect: E0382
// From rustc's tests/ui/closures/closure-no-copy-mut-env.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
//! Checks that closures do not implement `Copy` when they capture mutable references.

fn main() {
    let mut a = 5;
    let hello = || {
        a += 1;
    };

    let b = hello;
    let c = hello;
}
