//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/binding/match-with-at-binding-8391.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// https://github.com/rust-lang/rust/issues/8391

fn main() {
    let x = match Some(1) {
        ref _y @ Some(_) => 1,
        None => 2,
    };
    assert_eq!(x, 1);
}
