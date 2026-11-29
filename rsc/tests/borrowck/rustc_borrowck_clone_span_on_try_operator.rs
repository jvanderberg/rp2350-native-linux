//@ milestone: M5
//@ expect: E0507
// From rustc's tests/ui/borrowck/clone-span-on-try-operator.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#[derive(Clone)]
struct Foo;
impl Foo {
    fn foo(self) {}
}
fn main() {
    let foo = &Foo;
    (*foo).foo();
}
