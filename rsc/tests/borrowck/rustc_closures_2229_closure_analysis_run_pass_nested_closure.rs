//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/closures/2229_closure_analysis/run_pass/nested-closure.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Test whether if we can do precise capture when using nested clsoure.

struct Point {
    x: i32,
    y: i32,
}

fn main() {
    let mut p = Point { x: 5, y: 20 };

    // c1 should capture `p.x` via immutable borrow and
    // `p.y` via mutable borrow.
    let mut c1 = || {
        println!("{}", p.x);

        let incr = 10;

        let mut c2 = || p.y += incr;
        c2();

        println!("{}", p.y);
    };

    c1();

    // This should not throw an error because `p.x` is borrowed via Immutable borrow,
    // and multiple immutable borrow of the same place are allowed.
    let px = &p.x;

    println!("{}", px);

    c1();
}
