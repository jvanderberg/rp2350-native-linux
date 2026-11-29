//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/binding/fn-pattern-expected-type.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
pub fn main() {
    let f = |(x, y): (isize, isize)| {
        assert_eq!(x, 1);
        assert_eq!(y, 2);
    };
    f((1, 2));
}
