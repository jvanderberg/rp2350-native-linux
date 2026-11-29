//@ milestone: M5
//@ expect: E0384
// From rustc's tests/ui/borrowck/immutable-arg.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn foo(_x: u32) {
    _x = 4;
}

fn main() {}
