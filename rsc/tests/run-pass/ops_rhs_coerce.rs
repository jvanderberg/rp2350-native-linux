//@ milestone: M5
// An overloaded operator's right operand is a coercion site when one impl
// applies (rustc's): `s + &t` with `Add<&str>` takes `&String` as `&str`,
// and so does `+=` (gap D, found on String's impls).
use std::ops::{Add, AddAssign};
#[derive(Debug)]
struct S(String);
impl Add<&str> for S { type Output = S; fn add(mut self, o: &str) -> S { self.0.push_str(o); self } }
impl AddAssign<&str> for S { fn add_assign(&mut self, o: &str) { self.0.push_str(o); } }
fn main() {
    let t = String::from("b");
    let s = S(String::from("a")) + &t;
    let mut v = s + "c";
    v += &t;
    v += &String::from("d");
    println!("{:?}", v);
}
