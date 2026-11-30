//@ milestone: M6
// G77: patterns in fn parameters (closures already took them): tuples,
// references, structs, nested, `mut` bindings, in methods and generic fns.
struct P {
    x: i32,
    y: i32,
}
struct W(String, u8);
fn add(&(x, y): &(i32, i32)) -> i32 {
    x + y
}
fn swap<A, B>((a, b): (A, B)) -> (B, A) {
    (b, a)
}
fn norm(P { x, y }: &P) -> i32 {
    x * x + y * y
}
fn take(W(s, n): W) -> String {
    let mut s = s;
    for _ in 0..n {
        s.push('!');
    }
    s
}
fn bump((mut a, _): (u8, u8), [b, c]: [u8; 2]) -> u8 {
    a += 1;
    a + b + c
}
impl P {
    fn dot(&self, &P { x, y }: &P) -> i32 {
        self.x * x + self.y * y
    }
}
fn main() {
    println!("{}", add(&(2, 3)));
    println!("{:?}", swap((1u8, "one")));
    let p = P { x: 3, y: 4 };
    println!("{} {}", norm(&p), p.dot(&P { x: 1, y: 2 }));
    println!("{}", take(W(String::from("hi"), 2)));
    println!("{}", bump((1, 9), [2, 3]));
    let v = vec![(1, 2), (3, 4)];
    let s: i32 = v.iter().map(add).sum();
    println!("{}", s);
}
