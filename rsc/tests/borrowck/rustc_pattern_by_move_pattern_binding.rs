//@ milestone: M5
//@ expect: E0507
// From rustc's tests/ui/pattern/by-move-pattern-binding.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
enum E {
    Foo,
    Bar(String)
}

struct S {
    x: E
}

fn f(x: String) {}

fn main() {
    let s = S { x: E::Bar("hello".to_string()) };
    match &s.x {
        &E::Foo => {}
        &E::Bar(identifier) => f(identifier.clone())
    };
    match &s.x {
        &E::Foo => {}
        &E::Bar(ref identifier) => println!("{}", *identifier)
    };
    if let &E::Bar(identifier) = &s.x {
        f(identifier.clone());
    };
    let &E::Bar(identifier) = &s.x else {
        return;
    };
    f(identifier.clone());
}
