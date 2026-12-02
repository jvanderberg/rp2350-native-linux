//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/closures/2229_closure_analysis/run_pass/capture-disjoint-field-struct.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Test that we can immutably borrow field of an instance of a structure from within a closure,
// while having a mutable borrow to another field of the same instance outside the closure.

struct Point {
    x: i32,
    y: i32,
}

fn main() {
    let mut p = Point { x: 10, y: 10 };

    let c = || {
        println!("{}", p.x);
    };

    // `c` should only capture `p.x`, therefore mutating `p.y` is allowed.
    let py = &mut p.y;

    c();
    *py = 20;
}
