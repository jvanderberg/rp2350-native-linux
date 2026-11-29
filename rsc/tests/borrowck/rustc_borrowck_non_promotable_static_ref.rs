//@ milestone: M5
//@ expect: E0716
// From rustc's tests/ui/borrowck/non-promotable-static-ref.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
//Test for https://github.com/rust-lang/rust/issues/52049
//Tests that a non-promotable temp variable cannot be used as a static reference.
fn foo(_: &'static u32) {}

fn unpromotable<T>(t: T) -> T { t }

fn main() {
    foo(&unpromotable(5u32));
}
