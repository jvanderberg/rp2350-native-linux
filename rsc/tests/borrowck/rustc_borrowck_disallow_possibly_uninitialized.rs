//@ milestone: M5
//@ expect: E0381
// From rustc's tests/ui/borrowck/disallow-possibly-uninitialized.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Test that we don't allow partial initialization.
// This may be relaxed in the future (see #54987).

fn main() {
    let mut t: (u64, u64);
    t.0 = 1;
    t.1 = 1;

    let mut t: (u64, u64);
    t.1 = 1;
    t.0 = 1;

    let mut t: (u64, u64);
    t.0 = 1;

    let mut t: (u64,);
    t.0 = 1;
}
