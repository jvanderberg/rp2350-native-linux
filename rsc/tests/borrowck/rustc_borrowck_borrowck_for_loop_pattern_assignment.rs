//@ milestone: M5
//@ expect: E0384
// From rustc's tests/ui/borrowck/borrowck_for_loop_pattern_assignment.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
//! regression test for <https://github.com/rust-lang/rust/issues/155030>

fn main() {
    let nums: [u32; 3] = [1, 2, 3];
    for num in nums {
        num *= 2;
        println!("{num}");
    }
}
