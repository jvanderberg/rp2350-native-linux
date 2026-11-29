//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/closures/2229_closure_analysis/diagnostics/liveness_unintentional_copy.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![warn(unused)]
#![allow(dead_code)]

#[derive(Debug)]
struct MyStruct {
    a: i32,
    b: i32,
}

pub fn unintentional_copy_one() {
    let mut a = 1;
    let mut last = MyStruct { a: 1, b: 1 };
    let mut f = move |s| {
        last.a = s;
        a = s;
    };
    f(2);
    f(3);
    f(4);
}

pub fn unintentional_copy_two() {
    let mut a = 1;
    let mut sum = MyStruct { a: 1, b: 0 };
    (1..10).for_each(move |x| {
        sum.b += x;
        a += x;
    });
}

fn main() {
    unintentional_copy_one();
    unintentional_copy_two();
}
