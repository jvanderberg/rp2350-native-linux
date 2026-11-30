//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/pattern/usefulness/issue-72476-and-89393-associated-type.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// From https://github.com/rust-lang/rust/issues/72476
// and https://github.com/rust-lang/rust/issues/89393

trait Trait {
    type Projection;
}

struct A;
impl Trait for A {
    type Projection = bool;
}

struct B;
impl Trait for B {
    type Projection = (u32, u32);
}

struct Next<T: Trait>(T::Projection);

fn foo1(item: Next<A>) {
    match item {
        Next(true) => {}
        Next(false) => {}
    }
}

fn foo2(x: <A as Trait>::Projection) {
    match x {
        true => {}
        false => {}
    }
}

fn foo3(x: Next<B>) {
    let Next((_, _)) = x;
    match x {
        Next((_, _)) => {}
    }
}

fn foo4(x: <B as Trait>::Projection) {
    let (_, _) = x;
    match x {
        (_, _) => {}
    }
}

fn foo5<T: Trait>(x: <T as Trait>::Projection) {
    match x {
        _ => {}
    }
}

fn main() {}
