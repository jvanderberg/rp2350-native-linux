//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/nll/issue-48623-closure.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![allow(path_statements)]
#![allow(dead_code)]

struct WithDrop;

impl Drop for WithDrop {
    fn drop(&mut self) {}
}

fn reborrow_from_closure(r: &mut ()) -> &mut () {
    let d = WithDrop;
    (move || { d; &mut *r })()
}

fn main() {}
