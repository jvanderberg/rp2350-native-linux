//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/match/match-large-array.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
//! regression test for <https://github.com/rust-lang/rust/issues/17877>

fn main() {
    assert_eq!(match [0u8; 1024] {
        _ => 42_usize,
    }, 42_usize);

    assert_eq!(match [0u8; 1024] {
        [1, ..] => 0_usize,
        [0, ..] => 1_usize,
        _ => 2_usize
    }, 1_usize);
}
