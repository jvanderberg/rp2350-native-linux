//@ milestone: M3
//@ expect: E0382
// Using an array after a pattern moved its elements out.
struct T {
    v: i32,
}

fn main() {
    let arr = [T { v: 1 }, T { v: 2 }];
    let [a, _b] = arr;
    let [c, _d] = arr;
    println!("{} {}", a.v, c.v);
}
