//@ milestone: M5
//@ expect: E0381
// From rustc's tests/ui/borrowck/borrowck-init-in-fru.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#[derive(Clone)]
struct Point {
    x: isize,
    y: isize,
}

fn main() {
    let mut origin: Point;
    origin = Point { x: 10, ..origin };
    origin.clone();
}
