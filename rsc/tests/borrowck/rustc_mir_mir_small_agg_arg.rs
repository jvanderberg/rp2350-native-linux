//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/mir/mir_small_agg_arg.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![allow(unused_variables)]
fn foo((x, y): (i8, i8)) {
}

fn main() {
    foo((0, 1));
}
