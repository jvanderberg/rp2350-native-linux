//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/for-loop-while/liveness-assign-imm-local-after-loop.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![allow(dead_code)]
#![allow(unused_assignments)]

#![allow(unreachable_code)]
#![allow(unused_variables)]

fn test(_cond: bool) {
    let v: isize;
    v = 1;
    loop { } // loop never terminates, so no error is reported
    v = 2;
}

pub fn main() {
    // note: don't call test()... :)
}
