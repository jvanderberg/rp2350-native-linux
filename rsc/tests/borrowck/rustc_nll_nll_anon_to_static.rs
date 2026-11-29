//@ milestone: M5
//@ expect: reject
// From rustc's tests/ui/nll/nll-anon-to-static.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
//! regression test for issue <https://github.com/rust-lang/rust/issues/46983>
fn foo(x: &u32) -> &'static u32 {
    &*x
}

fn main() {}
