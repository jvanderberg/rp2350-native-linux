//@ milestone: M3
//@ expect: E0382
// Using a local after moving it into a struct literal.
struct In {
    v: i32,
}

struct Out {
    a: In,
}

fn main() {
    let i = In { v: 1 };
    let o = Out { a: i };
    println!("{} {}", o.a.v, i.v);
}
