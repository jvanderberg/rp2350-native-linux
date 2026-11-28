//@ milestone: M3
//@ expect: accept
// Moving locals into a struct literal, then using the struct.
struct In {
    v: i32,
}

struct Out {
    a: In,
    b: In,
}

fn main() {
    let x = In { v: 1 };
    let y = In { v: 2 };
    let o = Out { a: x, b: y };
    let Out { a, b } = o;
    println!("{} {}", a.v, b.v);
}
