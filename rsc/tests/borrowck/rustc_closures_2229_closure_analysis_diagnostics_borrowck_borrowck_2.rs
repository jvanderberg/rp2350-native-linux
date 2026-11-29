//@ milestone: M6
//@ expect: E0502
// From rustc's tests/ui/closures/2229_closure_analysis/diagnostics/borrowck/borrowck-2.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#[derive(Debug)]
struct Point {
    x: i32,
    y: i32,
}
fn main() {
    let mut p = Point {x: 1, y: 2 };

    let y = &p.y;
    let mut c = || {
       println!("{:?}", p);
       let x = &mut p.x;
    };
    c();
    println!("{}", y);
}
