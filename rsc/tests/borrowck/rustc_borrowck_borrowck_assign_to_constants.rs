//@ milestone: M5
//@ expect: E0594
// From rustc's tests/ui/borrowck/borrowck-assign-to-constants.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
static foo: isize = 5;

fn main() {
    // assigning to various global constants
    foo = 6;
}
