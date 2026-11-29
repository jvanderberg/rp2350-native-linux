//@ milestone: M5
//@ expect: reject
// From rustc's tests/ui/lifetimes/issue-90170-elision-mismatch.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
pub fn foo(x: &mut Vec<&u8>, y: &u8) { x.push(y); }

pub fn foo2(x: &mut Vec<&'_ u8>, y: &u8) { x.push(y); }

pub fn foo3<'a>(_other: &'a [u8], x: &mut Vec<&u8>, y: &u8) { x.push(y); }

fn main() {}
