//@ milestone: M5
//@ expect: E0506
// From rustc's tests/ui/borrowck/issue-81365-11.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
use std::ops::{Deref, DerefMut};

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

impl DerefMut for Container {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.target
    }
}

impl Container {
    fn bad_borrow(&mut self) {
        let first = &mut self.target_field;
        self.container_field = true;
        first;
    }
}

fn main() {}
