//@ milestone: M5
//@ expect: E0384
// From rustc's tests/ui/borrowck/borrowck-for-loop-deref-pattern-assignment.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
//! regression test for <https://github.com/rust-lang/rust/issues/148467>
//! Ensure the diagnostic suggests `for &(mut x) ...` (parenthesized) instead of `&mut x`.

fn main() {
    let nums: &[u32] = &[1, 2, 3];
    for &num in nums {
        num *= 2;
        println!("{num}");
    }
}
