//@ milestone: M3
//@ expect: E0507
struct S {
    name: Inner,
}

struct Inner {
    v: i32,
}

fn main() {
    let s = S { name: Inner { v: 1 } };
    let r = &s;
    let n = r.name;
    println!("{}", n.v);
}
