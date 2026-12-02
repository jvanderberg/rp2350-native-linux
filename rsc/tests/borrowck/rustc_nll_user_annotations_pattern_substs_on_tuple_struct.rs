//@ milestone: M5
//@ expect: E0597
// From rustc's tests/ui/nll/user-annotations/pattern_substs_on_tuple_struct.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
struct Foo<'a>(&'a u32);

fn in_let() {
    let y = 22;
    let foo = Foo(&y);
    let Foo::<'static>(_z) = foo;
}

fn in_match() {
    let y = 22;
    let foo = Foo(&y);
    match foo {
        Foo::<'static>(_z) => {
        }
    }
}

fn main() { }
