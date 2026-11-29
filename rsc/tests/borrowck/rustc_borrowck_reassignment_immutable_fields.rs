//@ milestone: M5
//@ expect: E0381
// From rustc's tests/ui/borrowck/reassignment_immutable_fields.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// This test is currently disallowed, but we hope someday to support it.
//
// FIXME(#21232)

fn assign_both_fields_and_use() {
    let x: (u32, u32);
    x.0 = 1;
    x.1 = 22;
    drop(x.0);
    drop(x.1);
}

fn assign_both_fields_the_use_var() {
    let x: (u32, u32);
    x.0 = 1;
    x.1 = 22;
    drop(x);
}

fn main() { }
