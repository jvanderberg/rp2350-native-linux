//@ milestone: M3
//@ expect: E0382
// Moving a field out leaves the whole struct partly moved.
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

fn use_outer(o: Outer) -> i32 {
    o.a.v + o.b.v
}

fn main() {
    let o = Outer { a: Inner { v: 1 }, b: Inner { v: 2 } };
    let x = take(o.a);
    println!("{} {}", x, o.b.v);
    println!("{}", use_outer(o));
}
