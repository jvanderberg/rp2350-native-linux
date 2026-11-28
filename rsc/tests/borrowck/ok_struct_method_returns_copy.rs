//@ milestone: M3
//@ expect: accept
// Reading through a method while a mutable borrow of another field is alive.
struct S {
    a: i32,
    b: i32,
}

fn main() {
    let mut s = S { a: 1, b: 2 };
    let rb = &mut s.b;
    let a = s.a;
    *rb += a;
    let total = s.a + s.b;
    println!("{}", total);
}
