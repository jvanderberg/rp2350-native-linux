//@ milestone: M5
//@ expect: reject
// From rustc's tests/ui/lifetimes/lifetime-errors/ex3-both-anon-regions-both-are-structs.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
struct Ref<'a> {
    x: &'a u32,
}

fn foo(mut x: Vec<Ref>, y: Ref) {
    x.push(y);
}

fn main() {}
