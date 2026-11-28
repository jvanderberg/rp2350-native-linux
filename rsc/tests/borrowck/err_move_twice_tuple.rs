//@ milestone: M5
//@ expect: E0382
// One value moved twice in a single tuple expression.
struct S {
    v: i32,
}

fn main() {
    let s = S { v: 1 };
    let t = (s, s);
    println!("{}", t.0.v);
}
