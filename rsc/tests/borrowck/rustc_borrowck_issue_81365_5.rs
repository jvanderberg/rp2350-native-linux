//@ milestone: M5
//@ expect: E0506
// From rustc's tests/ui/borrowck/issue-81365-5.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
use std::ops::Deref;

struct DerefTarget {
    target_field: bool,
}

impl DerefTarget {
    fn get(&self) -> &bool {
        &self.target_field
    }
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

impl Container {
    fn bad_borrow(&mut self) {
        let first = self.get();
        self.container_field = true;
        first;
    }
}

fn main() {}
