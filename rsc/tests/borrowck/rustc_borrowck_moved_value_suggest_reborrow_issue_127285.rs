//@ milestone: M5
//@ expect: E0382
// From rustc's tests/ui/borrowck/moved-value-suggest-reborrow-issue-127285.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![allow(dead_code)]

struct X(u32);

impl X {
    fn f(&mut self) {
        generic(self);
        self.0 += 1;
    }
}

fn generic<T>(_x: T) {}

fn main() {}
