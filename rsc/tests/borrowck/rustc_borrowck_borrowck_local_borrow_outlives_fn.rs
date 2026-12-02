//@ milestone: M5
//@ expect: E0515
// From rustc's tests/ui/borrowck/borrowck-local-borrow-outlives-fn.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn cplusplus_mode(x: isize) -> &'static isize {
    &x
}

fn main() {}
