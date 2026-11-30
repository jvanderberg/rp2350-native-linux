//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/coercion/coerce-reborrow-imm-vec-arg.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![allow(dead_code)]

fn sum(x: &[isize]) -> isize {
    let mut sum = 0;
    for y in x { sum += *y; }
    return sum;
}

fn sum_mut(y: &mut [isize]) -> isize {
    sum(y)
}

fn sum_imm(y: &[isize]) -> isize {
    sum(y)
}

pub fn main() {}
