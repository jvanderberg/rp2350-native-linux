//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/structs-enums/struct-field-shorthand.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
struct Foo {
    x: i32,
    y: bool,
    z: i32
}

struct Bar {
    x: i32
}

pub fn main() {
    let (x, y, z) = (1, true, 2);
    let a = Foo { x, y: y, z };
    assert_eq!(a.x, x);
    assert_eq!(a.y, y);
    assert_eq!(a.z, z);

    let b = Bar { x, };
    assert_eq!(b.x, x);

    let c = Foo { z, y, x };
    assert_eq!(c.x, x);
    assert_eq!(c.y, y);
    assert_eq!(c.z, z);
}
