//@ milestone: M5
//@ expect: E0381
// From rustc's tests/ui/moves/assign-value-after-at-pattern-issue-145564.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![allow(unused_variables)]

fn main() {
    let ref mut x @ _v;
    *x = 1;

    let a @ _b: i32;
    println!("{}", a);

    let ref c @ _d: i32;
    println!("{:?}", c);

    let ref e: i32;
    println!("{:?}", e);

    let ref mut y;
    *y = 1;
}
