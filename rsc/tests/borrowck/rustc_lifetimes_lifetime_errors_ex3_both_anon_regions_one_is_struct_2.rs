//@ milestone: M5
//@ expect: E0384
// From rustc's tests/ui/lifetimes/lifetime-errors/ex3-both-anon-regions-one-is-struct-2.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
struct Ref<'a, 'b> { a: &'a u32, b: &'b u32 }

fn foo(mut x: Ref, y: &u32) {
    y = x.b;
}

fn main() { }
