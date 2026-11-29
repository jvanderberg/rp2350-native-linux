//@ milestone: M5
//@ expect: E0597
// From rustc's tests/ui/nll/user-annotations/pattern_substs_on_tuple_enum_variant.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
enum Foo<'a> {
    Bar(&'a u32)
}

fn in_let() {
    let y = 22;
    let foo = Foo::Bar(&y);
    let Foo::Bar::<'static>(_z) = foo;
}

fn in_match() {
    let y = 22;
    let foo = Foo::Bar(&y);
    match foo {
        Foo::Bar::<'static>(_z) => {
        }
    }
}

fn main() { }
