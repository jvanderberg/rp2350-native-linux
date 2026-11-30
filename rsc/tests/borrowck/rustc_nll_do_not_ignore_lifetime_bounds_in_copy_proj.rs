//@ milestone: M5
//@ expect: E0597
// From rustc's tests/ui/nll/do-not-ignore-lifetime-bounds-in-copy-proj.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Test that the 'static bound from the Copy impl is respected. Regression test for #29149.

#[derive(Clone)]
struct Foo<'a>(&'a u32);
impl Copy for Foo<'static> {}

fn main() {
    let s = 2;
    let a = (Foo(&s),);
    drop(a.0);
    drop(a.0);
}
