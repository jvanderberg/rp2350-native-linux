//@ milestone: M5
//@ expect: accept
//@ known: H: derive(PartialEq, Eq) over Vec<()> needs std-lite's PartialEq/Eq for Vec<T> (step 5)
// From rustc's tests/ui/pattern/issue-110508.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![deny(dead_code)]

#[derive(PartialEq, Eq)]
pub enum Foo {
    FooA(()),
    FooB(Vec<()>),
}

impl Foo {
    const A1: Foo = Foo::FooA(());
    const A2: Foo = Self::FooA(());
    const A3: Self = Foo::FooA(());
    const A4: Self = Self::FooA(());
    const A5: u32 = 1;
}

fn main() {
    let foo = Foo::FooA(());

    match foo {
        Foo::A1 => {},
        _ => {},
    }

    match foo {
        Foo::A2 => {},
        _ => {},
    }

    match foo {
        Foo::A3 => {},
        _ => {},
    }

    match foo {
        Foo::A4 => {},
        _ => {},
    }

    match 3 {
        Foo::A5..5 => {}
        _ => {}
    }
}
