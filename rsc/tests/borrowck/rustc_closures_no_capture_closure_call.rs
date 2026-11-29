//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/closures/no-capture-closure-call.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
//! Sanity check for no capture closures


pub fn main() {
    let _x: Box<_> = Box::new(1);
    let lam_move = || {};
    lam_move();
}
