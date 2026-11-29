//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/liveness/liveness-assign-imm-local-after-ret.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![allow(unreachable_code)]

#![allow(dead_code)]

fn test() {
    let _v: isize;
    _v = 1;
    return;
    _v = 2;
}

pub fn main() {
}
