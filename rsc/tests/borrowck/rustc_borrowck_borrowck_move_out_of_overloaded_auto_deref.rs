//@ milestone: M5
//@ expect: E0507
// From rustc's tests/ui/borrowck/borrowck-move-out-of-overloaded-auto-deref.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
use std::rc::Rc;

pub fn main() {
    let _x = Rc::new(vec![1, 2]).into_iter();
}
