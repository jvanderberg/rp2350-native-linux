//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/coercion/basic-ptr-coercions.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
//! Tests basic pointer coercions


pub fn main() {
    // &mut -> &
    let x: &mut isize = &mut 42;
    let _x: &isize = x;
    let _x: &isize = &mut 42;

    // & -> *const
    let x: &isize = &42;
    let _x: *const isize = x;
    let _x: *const isize = &42;

    // &mut -> *const
    let x: &mut isize = &mut 42;
    let _x: *const isize = x;
    let _x: *const isize = &mut 42;

    // *mut -> *const
    let _x: *mut isize = &mut 42;
    let _x: *const isize = x;
}
