//@ milestone: M3
//@ expect: E0508
struct T {
    v: i32,
}

fn main() {
    let a = [T { v: 1 }, T { v: 2 }];
    let i = 1;
    let t = a[i];
    println!("{}", t.v);
}
