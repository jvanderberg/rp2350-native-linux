//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/regions/regions-dependent-let-ref.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Test lifetimes are linked properly when we take reference
// to interior.


struct Foo(isize);
pub fn main() {
    // Here the lifetime of the `&` should be at least the
    // block, since a ref binding is created to the interior.
    let &Foo(ref _x) = &Foo(3);
}
