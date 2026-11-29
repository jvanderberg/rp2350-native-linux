//@ milestone: M6
//@ expect: E0502
// From rustc's tests/ui/closures/2229_closure_analysis/diagnostics/simple-struct-min-capture.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Test that borrow checker error is accurate and that min capture pass of the
// closure analysis is working as expected.

#[derive(Debug)]
struct Point {
    x: i32,
    y: i32,
}

fn main() {
    let mut p = Point { x: 10, y: 20 };

    // `p` is captured via mutable borrow.
    let mut c = || {
        p.x += 10;
        println!("{:?}", p);
    };


    println!("{:?}", p);
    c();
}
