//@ milestone: M5
// Operators on a type parameter with two bounds of one operator trait
// (`T: Add<i32> + Add<T>`): the right operand's type picks the bound
// (gap E); a double deref coercion to one impl's Rhs (`&Box<String>` to
// `&str`), `&&i32` to `&i32`, and a type with two impls where the operand
// picks (no coercion).
use std::ops::{Add, AddAssign, Mul};
#[derive(Clone, Copy, Debug)]
struct V(i32);
impl Add for V { type Output = V; fn add(self, o: V) -> V { V(self.0 + o.0) } }
impl Add<i32> for V { type Output = V; fn add(self, o: i32) -> V { V(self.0 + o) } }
impl Mul<i32> for V { type Output = V; fn mul(self, o: i32) -> V { V(self.0 * o) } }
struct W(i32);
impl AddAssign<&i32> for W { fn add_assign(&mut self, o: &i32) { self.0 += *o; } }
struct S(String);
impl Add<&str> for S { type Output = S; fn add(mut self, o: &str) -> S { self.0.push_str(o); self } }
fn f<T: Add<i32, Output = T> + Add<T, Output = T> + Copy>(a: T, b: T) -> T {
    a + b + 1
}
fn g<T>(a: T, k: i32) -> T
where
    T: Add<i32, Output = T> + Add<T, Output = T> + Mul<i32, Output = T> + Copy,
{
    let d = a * 2;
    d + a + k
}
fn main() {
    println!("{:?} {:?}", f(V(2), V(3)), g(V(5), 4));
    println!("{:?} {:?}", V(1) + V(2), V(1) + 5);
    let mut w = W(1);
    let seven = 7;
    w += &&seven;
    let bx = Box::new(String::from("x"));
    let s = S(String::from("a")) + &bx;
    println!("{} {}", w.0, s.0);
}
