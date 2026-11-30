//@ milestone: M6
// B-hunt (G134): blanket impls for T: ?Sized, &T and &mut T beside dyn-object borrows
use std::collections::HashMap;
use std::fmt::Display;
trait Shape { fn area(&self) -> i32; fn name(&self) -> &str; }
struct Sq { s: i32, n: String }
impl Shape for Sq { fn area(&self) -> i32 { self.s * self.s } fn name(&self) -> &str { &self.n } }
trait Describe { fn describe(&self) -> String; }
impl<T: Display + ?Sized> Describe for T { fn describe(&self) -> String { format!("<{}>", self) } }
trait Total { fn total(&self) -> i32; }
impl<T: Shape + ?Sized> Total for &T { fn total(&self) -> i32 { (**self).area() } }
impl<T: Shape + ?Sized> Total for &mut T { fn total(&self) -> i32 { (**self).area() * 2 } }
fn biggest<'a>(v: &'a [Box<dyn Shape>]) -> Option<&'a str> {
    let mut best: Option<&'a dyn Shape> = None;
    for s in v { if best.map_or(true, |b| s.area() > b.area()) { best = Some(&**s); } }
    best.map(|b| b.name())
}
fn main() {
    let mut v: Vec<Box<dyn Shape>> = Vec::new();
    v.push(Box::new(Sq { s: 2, n: "two".to_string() }));
    v.push(Box::new(Sq { s: 3, n: "three".to_string() }));
    let b = biggest(&v);
    println!("{:?}", b);
    v.push(Box::new(Sq { s: v.len() as i32, n: "len".to_string() }));
    let mut by_name: HashMap<&str, i32> = HashMap::new();
    for s in &v { *by_name.entry(s.name()).or_insert(0) += s.area(); }
    let mut ks: Vec<_> = by_name.iter().collect();
    ks.sort();
    println!("{:?}", ks);
    let name = String::from("x");
    println!("{} {} {}", name.describe(), 5.describe(), "s".describe());
    let mut sq = Sq { s: 4, n: String::new() };
    let r = &sq;
    println!("{}", r.total());
    let m = &mut sq;
    println!("{}", m.total());
    m.s += 1;
    println!("{}", sq.area());
    let mut counts = [0usize; 4];
    for (i, s) in v.iter().enumerate() { counts[i % 4] += s.area() as usize; }
    let (lo, hi) = counts.split_at_mut(2);
    lo[0] += hi[0];
    println!("{:?}", counts);
}
