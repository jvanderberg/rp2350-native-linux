//@ milestone: M5
//@ expect: E0507
// Moving a non-Copy field out of a static.
struct S(u8);
struct W {
    s: S,
}

static W0: W = W { s: S(1) };

fn main() {
    let s = W0.s;
    println!("{}", s.0);
}
