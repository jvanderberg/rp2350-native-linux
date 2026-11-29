//@ milestone: M5
//@ expect: E0597
// From rustc's tests/ui/nll/user-annotations/cast_static_lifetime.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![allow(warnings)]

fn main() {
    let x = 22_u32;
    let y: &u32 = (&x) as &'static u32;
}
