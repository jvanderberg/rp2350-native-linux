//@ milestone: M6
// G35: return-position `impl Trait`: the body's type, its bound checked; callers see it,
// a generic fn's per instantiation, a borrowed one's lifetime tied to its inputs.
use std::fmt::Display;
fn main() { for x in evens(7) { println!("{}", x); } let v = vec![1u32, 5, 9]; let s: u32 = big(&v, 2).sum(); println!("{}", s);
  println!("{}", show(3)); let w = W(4); for c in w.items() { print!("{} ", c); } println!();
  let t: Vec<u64> = lits().collect(); println!("{:?}", t); let f = adder(2); println!("{}", f(5));
  let g: Vec<String> = mapped(vec![1i32, 2], |x| x * 10).map(|x| x.to_string()).collect(); println!("{:?}", g); }
fn evens(n: u32) -> impl Iterator<Item = u32> { (0..n).filter(|x| x % 2 == 0) }
fn big<'a>(v: &'a [u32], m: u32) -> impl Iterator<Item = u32> + 'a { v.iter().copied().filter(move |&x| x > m) }
fn show(x: i32) -> impl Display { x * 2 }
struct W(u8);
impl W { fn items(&self) -> impl Iterator<Item = u8> + '_ { (0..self.0).map(|i| i * 2) } }
fn lits() -> impl Iterator<Item = u64> { 0..3 }
fn adder(k: i32) -> impl Fn(i32) -> i32 { move |x| x + k }
fn mapped<T, U, F: FnMut(T) -> U>(v: Vec<T>, f: F) -> impl Iterator<Item = U> { v.into_iter().map(f) }
