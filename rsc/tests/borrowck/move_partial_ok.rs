//@ milestone: M3
//@ expect: accept
// Moving one field leaves the other usable.
struct Inner {
    v: i32,
}

struct Outer {
    a: Inner,
    b: Inner,
}

fn take(i: Inner) -> i32 {
    i.v
}

fn main() {
    let o = Outer { a: Inner { v: 1 }, b: Inner { v: 2 } };
    let x = take(o.a);
    let y = take(o.b);
    println!("{} {}", x, y);
}
