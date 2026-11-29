//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/pattern/check-struct-pat-fields-stability-issue-138319.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
struct Point {
    #[deprecated = "x is deprecated"]
    _x: i32,
    _y: i32,
}

fn main() {
    let p = Point { _x: 1, _y: 2 };
    // Before fix, it report an warning
    let Point { #[expect(deprecated)]_x, .. } = p;
}
