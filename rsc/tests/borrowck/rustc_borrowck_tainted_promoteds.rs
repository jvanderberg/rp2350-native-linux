//@ milestone: M5
//@ expect: E0384
// From rustc's tests/ui/borrowck/tainted-promoteds.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Regression test for issue #110856, where a borrowck error for a MIR tainted
// all promoteds within. This in turn generated a spurious "erroneous constant
// used" note when trying to evaluate a promoted.

pub fn f() -> u32 {
    let a = 0;
    a = &0 * &1 * &2 * &3;
    a
}

fn main() {}
