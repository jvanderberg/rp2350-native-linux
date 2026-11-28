//@ milestone: M3
//@ expect: accept
// A Copy struct passed by value stays usable.
#[derive(Clone, Copy)]
struct V {
    a: i32,
}

fn take(v: V) -> i32 {
    v.a
}

fn main() {
    let v = V { a: 5 };
    let x = take(v);
    let y = take(v);
    println!("{} {} {}", x, y, v.a);
}
