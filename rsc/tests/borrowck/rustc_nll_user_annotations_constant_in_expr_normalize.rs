//@ milestone: M5
//@ expect: reject
// From rustc's tests/ui/nll/user-annotations/constant-in-expr-normalize.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
trait Mirror {
    type Me;
}

impl<T> Mirror for T {
    type Me = T;
}

trait Foo<'a> {
    const C: <&'a u32 as Mirror>::Me;
}

impl<'a, T> Foo<'a> for T {
    const C: &'a u32 = &22;
}

fn foo<'a>(_: &'a u32) -> &'static u32 {
    <() as Foo<'a>>::C
}

fn main() {
}
