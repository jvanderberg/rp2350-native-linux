//@ milestone: M6
// B-hunt (G136): borrowed and boxed dyn Display/Debug, a Box<dyn Debug + 'a> log of borrows
use std::fmt::{self, Debug, Display};
struct Pt { x: i32, y: i32 }
impl Display for Pt { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { write!(f, "({}, {})", self.x, self.y) } }
impl Debug for Pt { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { write!(f, "Pt{}", self) } }
fn show_all(items: &[&dyn Display]) -> String {
    let mut s = String::new();
    for i in items { s.push_str(&i.to_string()); s.push(' '); }
    s
}
fn longest<'a>(a: &'a dyn Display, b: &'a dyn Display) -> &'a dyn Display {
    if a.to_string().len() >= b.to_string().len() { a } else { b }
}
struct Log<'a> { items: Vec<Box<dyn Debug + 'a>> }
impl<'a> Log<'a> {
    fn add<T: Debug + 'a>(&mut self, t: T) -> &mut Self { self.items.push(Box::new(t)); self }
}
fn main() {
    let p = Pt { x: 1, y: 2 };
    let name = String::from("pt");
    let n = 7;
    let v: Vec<&dyn Display> = vec![&p, &name, &n];
    println!("{}", show_all(&v));
    let l = longest(&p, &name);
    println!("{} {:?}", l, &p as &dyn Debug);
    let mut log = Log { items: Vec::new() };
    log.add(&p).add(&name[..1]).add(n);
    for i in &log.items { println!("{:?}", i); }
    let mut ds: Vec<Box<dyn Display>> = Vec::new();
    ds.push(Box::new(Pt { x: 3, y: 4 }));
    ds.push(Box::new(name.clone()));
    let first: &dyn Display = &*ds[0];
    println!("{} {}", first, ds.len());
    let s = format!("{:>8}|{:<4}|", name, n);
    println!("{}", s);
}
