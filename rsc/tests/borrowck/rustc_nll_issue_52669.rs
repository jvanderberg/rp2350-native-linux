//@ milestone: M5
//@ expect: E0382
// From rustc's tests/ui/nll/issue-52669.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
struct A {
    b: B,
}

#[derive(Clone)]
struct B;

fn foo(_: A) {}

fn bar(mut a: A) -> B {
    a.b = B;
    foo(a);
    a.b.clone()
}

fn main() {}
