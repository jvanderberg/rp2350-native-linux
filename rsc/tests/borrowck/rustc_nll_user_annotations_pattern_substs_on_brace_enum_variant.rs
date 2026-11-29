//@ milestone: M5
//@ expect: E0597
// From rustc's tests/ui/nll/user-annotations/pattern_substs_on_brace_enum_variant.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
enum Foo<'a> {
    Bar { field: &'a u32 }
}

fn in_let() {
    let y = 22;
    let foo = Foo::Bar { field: &y };
    let Foo::Bar::<'static> { field: _z } = foo;
}

fn in_match() {
    let y = 22;
    let foo = Foo::Bar { field: &y };
    match foo {
        Foo::Bar::<'static> { field: _z } => {
        }
    }
}

fn main() { }
