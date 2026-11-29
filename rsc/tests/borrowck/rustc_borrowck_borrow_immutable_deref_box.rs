//@ milestone: M5
//@ expect: E0596
// From rustc's tests/ui/borrowck/borrow-immutable-deref-box.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
//! regression test for issue <https://github.com/rust-lang/rust/issues/36400>
fn f(x: &mut u32) {}

fn main() {
    let x = Box::new(3);
    f(&mut *x);
}
