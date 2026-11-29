//@ milestone: M5
//@ expect: E0596
// From rustc's tests/ui/borrowck/issue-62387-suggest-iter-mut.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![allow(unused_mut)]
#![allow(dead_code)]

#[derive(Debug)]
struct A {
    a: i32,
}

impl A {
    fn double(&mut self) {
        self.a += self.a
    }
}

fn baz() {
    let mut v = [A { a: 4 }];
    v.iter().for_each(|a| a.double());
    println!("{:?}", v);
}

fn bar() {
    let mut v = [A { a: 4 }];
    v.iter().rev().rev().for_each(|a| a.double());
    println!("{:?}", v);
}

fn main() {}
