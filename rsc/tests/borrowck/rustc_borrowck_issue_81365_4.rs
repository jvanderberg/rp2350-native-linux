//@ milestone: M5
//@ expect: E0506
// From rustc's tests/ui/borrowck/issue-81365-4.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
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

struct Outer {
    container: Container,
    outer_field: bool,
}

impl Deref for Outer {
    type Target = Container;
    fn deref(&self) -> &Self::Target {
        &self.container
    }
}

impl Outer {
    fn bad_borrow(&mut self) {
        let first = &self.target_field;
        self.outer_field = true;
        first;
    }
}

fn main() {}
