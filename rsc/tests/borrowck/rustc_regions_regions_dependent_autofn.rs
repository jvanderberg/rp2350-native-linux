//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/regions/regions-dependent-autofn.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Test lifetimes are linked properly when we autoslice a vector.
// Issue #3148.


fn subslice<F>(v: F) -> F where F: FnOnce() { v }

fn both<F>(v: F) -> F where F: FnOnce() {
    subslice(subslice(v))
}

pub fn main() {
    both(main);
}
