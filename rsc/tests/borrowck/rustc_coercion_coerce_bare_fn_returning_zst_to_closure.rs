//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/coercion/coerce-bare-fn-returning-zst-to-closure.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
//! Regression test for https://github.com/rust-lang/rust/issues/18539

// Test that coercing bare fn's that return a zero sized type to
// a closure doesn't cause an LLVM ERROR


struct Foo;

fn uint_to_foo(_: usize) -> Foo {
    Foo
}

#[allow(unused_must_use)]
fn main() {
    (0..10).map(uint_to_foo);
}
