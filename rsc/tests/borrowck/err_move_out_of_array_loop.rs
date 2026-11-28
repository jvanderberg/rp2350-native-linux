//@ milestone: M3
//@ expect: E0508
// Moving elements out of an array by index.
struct T {
    v: i32,
}

fn main() {
    let a = [T { v: 1 }, T { v: 2 }];
    let mut s = 0;
    for i in 0..2 {
        let t = a[i];
        s += t.v;
    }
    println!("{}", s);
}
