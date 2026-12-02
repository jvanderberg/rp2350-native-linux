//@ milestone: M5
//@ expect: E0506
// From rustc's tests/ui/borrowck/issue-81365-6.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
use std::ops::Deref;

struct Container {
    target: Vec<()>,
    container_field: bool,
}

impl Deref for Container {
    type Target = [()];
    fn deref(&self) -> &Self::Target {
        &self.target
    }
}

impl Container {
    fn bad_borrow(&mut self) {
        let first = &self[0];
        self.container_field = true;
        first;
    }
}

fn main() {}
