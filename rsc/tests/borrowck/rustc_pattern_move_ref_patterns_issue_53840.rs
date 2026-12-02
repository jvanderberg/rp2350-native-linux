//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/pattern/move-ref-patterns/issue-53840.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
enum E {
    Foo(String, String, String),
}

struct Bar {
    a: String,
    b: String,
}

fn main() {
    let bar = Bar { a: "1".to_string(), b: "2".to_string() };
    match E::Foo("".into(), "".into(), "".into()) {
        E::Foo(a, b, ref c) => {}
    }
    match bar {
        Bar { a, ref b } => {}
    }
}
