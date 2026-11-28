//@ milestone: M3
//@ expect: accept
// Moving non-Copy elements out of an array by value with a pattern.
struct T {
    v: i32,
}

fn main() {
    let arr = [T { v: 1 }, T { v: 2 }];
    let [a, b] = arr;
    println!("{} {}", a.v, b.v);
}
