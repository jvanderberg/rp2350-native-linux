//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/match/match-on-negative-integer-ranges.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn main() {
    assert_eq!(false, match -50_i8 { -128i8..=-101i8 => true, _ => false, });

    assert_eq!(false, if let -128i8..=-101i8 = -50_i8 { true } else { false });
}
