//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/regions/regions-self-in-enums.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![allow(unused_mut)]
#![allow(non_camel_case_types)]

enum int_wrapper<'a> {
    int_wrapper_ctor(&'a isize)
}

pub fn main() {
    let x = 3;
    let y = int_wrapper::int_wrapper_ctor(&x);
    let mut z : &isize;
    match y {
        int_wrapper::int_wrapper_ctor(zz) => { z = zz; }
    }
    println!("{}", *z);
}
