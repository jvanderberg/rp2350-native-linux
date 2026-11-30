//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/closures/fn-sugar-in-boxed-trait-object.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
//! Regression test for https://github.com/rust-lang/rust/issues/17897

fn action(mut cb: Box<dyn FnMut(usize) -> usize>) -> usize {
    cb(1)
}

pub fn main() {
    println!("num: {}", action(Box::new(move |u| u)));
}
