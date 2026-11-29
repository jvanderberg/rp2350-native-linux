//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/regions/owned-implies-static.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn f<T: 'static>(_x: T) {}

pub fn main() {
    f(Box::new(5));
}
