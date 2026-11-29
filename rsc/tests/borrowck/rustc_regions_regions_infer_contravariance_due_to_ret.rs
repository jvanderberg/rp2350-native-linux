//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/regions/regions-infer-contravariance-due-to-ret.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![allow(non_camel_case_types)]


struct boxed_int<'a> {
    f: &'a isize,
}

fn max<'r>(bi: &'r boxed_int, f: &'r isize) -> isize {
    if *bi.f > *f {*bi.f} else {*f}
}

fn with(bi: &boxed_int) -> isize {
    let i = 22;
    max(bi, &i)
}

pub fn main() {
    let g = 21;
    let foo = boxed_int { f: &g };
    assert_eq!(with(&foo), 22);
}
