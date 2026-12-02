//@ milestone: M5
//@ expect: E0506
// From rustc's tests/ui/borrowck/issue-81365-7.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
use std::ops::Deref;

struct DerefTarget {
    target_field: bool,
}
struct Container {
    target: DerefTarget,
    container_field: bool,
}

impl Deref for Container {
    type Target = DerefTarget;
    fn deref(&self) -> &Self::Target {
        &self.target
    }
}

fn bad_borrow(c: &mut Container) {
    let first = &c.target_field;
    c.container_field = true;
    first;
}

fn main() {}
