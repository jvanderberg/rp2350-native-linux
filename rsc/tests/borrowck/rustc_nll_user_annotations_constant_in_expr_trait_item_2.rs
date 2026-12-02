//@ milestone: M5
//@ expect: reject
// From rustc's tests/ui/nll/user-annotations/constant-in-expr-trait-item-2.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
trait Foo<'a> {
    const C: &'a u32;
}

impl<'a, T> Foo<'a> for T {
    const C: &'a u32 = &22;
}

fn foo<'a, T: Foo<'a>>() -> &'static u32 {
    <T as Foo<'a>>::C
}

fn main() {
}
