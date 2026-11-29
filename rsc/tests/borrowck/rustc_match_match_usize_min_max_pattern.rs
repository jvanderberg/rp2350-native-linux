//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/match/match-usize-min-max-pattern.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
//! regression test for <https://github.com/rust-lang/rust/issues/37686>
fn main() {
    match (0, 0) {
        (usize::MIN, usize::MAX) => {}
        _ => {}
    }
}
