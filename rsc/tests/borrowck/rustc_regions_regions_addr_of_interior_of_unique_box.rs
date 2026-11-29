//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/regions/regions-addr-of-interior-of-unique-box.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![allow(dead_code)]


struct Point {
    x: isize,
    y: isize
}

struct Character {
    pos: Box<Point>,
}

fn get_x(x: &Character) -> &isize {
    // interesting case because the scope of this
    // borrow of the unique pointer is in fact
    // larger than the fn itself
    return &x.pos.x;
}

pub fn main() {
}
