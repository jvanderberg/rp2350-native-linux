//@ milestone: M6
// G133: `impl Trait for dyn Other` (dyn draft 3.4.1): a crate trait, Debug
// and PartialEq for `dyn Shape`, through &dyn, Box<dyn> and a Vec of them.
use std::fmt;
trait Shape { fn area(&self) -> u32; fn name(&self) -> String { String::from("shape") } }
struct Sq(u32);
impl Shape for Sq { fn area(&self) -> u32 { self.0 * self.0 } fn name(&self) -> String { format!("sq{}", self.0) } }
struct Circle(u32);
impl Shape for Circle { fn area(&self) -> u32 { 3 * self.0 * self.0 } }
// a trait implemented for the dyn type itself
trait Describe { fn describe(&self) -> String; }
impl Describe for dyn Shape {
    fn describe(&self) -> String { format!("{} of area {}", self.name(), self.area()) }
}
impl fmt::Debug for dyn Shape {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { write!(f, "Shape({})", self.area()) }
}
impl PartialEq for dyn Shape {
    fn eq(&self, o: &dyn Shape) -> bool { self.area() == o.area() }
}
fn show(s: &(dyn Shape + 'static)) -> String { s.describe() }
fn main() {
    let v: Vec<Box<dyn Shape>> = vec![Box::new(Sq(2)), Box::new(Circle(1))];
    for s in v.iter() {
        println!("{}", s.describe());
        println!("{:?}", s);
    }
    println!("{}", show(&Sq(3)));
    let a: &dyn Shape = &Sq(2);
    let b: &dyn Shape = &Sq(2);
    println!("{} {}", a == b, *v[0] == *v[1]);
    println!("{:?}", v);
}
