//@ milestone: M6
//@ expect: E0597
//@ known: borrowck: E0373 for E0597 (an `impl FnMut` return: rustc blames the opaque type; rsc has the hidden type)
// From rustc's tests/ui/closures/2229_closure_analysis/diagnostics/borrowck/borrowck-4.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#[derive(Debug)]
struct Point {
    x: i32,
    y: i32,
}
fn foo () -> impl FnMut() {
    let mut p = Point {x: 1, y: 2 };
    let mut c = || {
       p.x += 5;
       println!("{:?}", p);
    };
    c
}
fn main() {
    let mut c = foo();
    c();
}
