//@ milestone: M5
//@ expect: E0597
// From rustc's tests/ui/nll/user-annotations/pattern_substs_on_brace_struct.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
struct Foo<'a> { field: &'a u32 }

fn in_let() {
    let y = 22;
    let foo = Foo { field: &y };
    let Foo::<'static> { field: _z } = foo;
}

fn in_main() {
    let y = 22;
    let foo = Foo { field: &y };
    match foo {
        Foo::<'static> { field: _z } => {
        }
    }
}

fn main() { }
