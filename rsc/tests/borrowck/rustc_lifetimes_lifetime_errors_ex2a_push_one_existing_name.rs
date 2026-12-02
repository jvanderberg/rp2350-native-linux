//@ milestone: M5
//@ expect: E0621
// From rustc's tests/ui/lifetimes/lifetime-errors/ex2a-push-one-existing-name.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
struct Ref<'a, T: 'a> {
    data: &'a T
}

fn foo<'a>(x: &mut Vec<Ref<'a, i32>>, y: Ref<i32>) {
    x.push(y);
}

fn main() { }
