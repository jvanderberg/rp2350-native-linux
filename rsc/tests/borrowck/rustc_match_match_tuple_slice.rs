//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/match/match-tuple-slice.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
//! regression test for <https://github.com/rust-lang/rust/issues/16648>
fn main() {
    let x: (isize, &[isize]) = (2, &[1, 2]);
    assert_eq!(match x {
        (0, &[_, _]) => 0,
        (1, _) => 1,
        (2, &[_, _]) => 2,
        (2, _) => 3,
        _ => 4
    }, 2);
}
