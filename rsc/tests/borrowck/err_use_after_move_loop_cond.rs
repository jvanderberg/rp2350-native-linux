//@ milestone: M3
//@ expect: E0382
// A value moved in a loop whose condition doesn't stop the second iteration.
struct S {
    v: i32,
}

fn eat(s: S) -> i32 {
    s.v
}

fn main() {
    let s = S { v: 1 };
    let mut n = 0;
    while n < 2 {
        n += eat(s);
    }
    println!("{}", n);
}
