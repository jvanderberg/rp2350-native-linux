//@ milestone: M5
//@ expect: E0515
// From rustc's tests/ui/borrowck/return-ref-to-temporary.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
//! regression test for issue https://github.com/rust-lang/rust/issues/46472
fn bar<'a>() -> &'a mut u32 {
    &mut 4
}

fn main() {}
