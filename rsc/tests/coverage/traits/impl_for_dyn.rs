//@ rank: 3
//@ item: `impl Trait for dyn X` (Debug, a user trait) and a blanket impl over `T: ?Sized` (G133)
//@ src: std-style impls
use std::fmt;
trait Shape { fn area(&self) -> f64; fn name(&self) -> &str; }
struct Sq(f64);
impl Shape for Sq { fn area(&self) -> f64 { self.0 * self.0 } fn name(&self) -> &str { "sq" } }
impl fmt::Debug for dyn Shape {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { write!(f, "{}({})", self.name(), self.area()) }
}
trait Describe { fn describe(&self) -> String; }
impl Describe for dyn Shape { fn describe(&self) -> String { format!("a {} of area {}", self.name(), self.area()) } }
trait Twice { fn twice(&self) -> f64; }
impl<T: Shape + ?Sized> Twice for T { fn twice(&self) -> f64 { 2.0 * self.area() } }
fn main() {
    let shapes: Vec<Box<dyn Shape>> = vec![Box::new(Sq(2.0)), Box::new(Sq(1.5))];
    println!("{:?}", shapes);
    for s in &shapes { println!("{} {}", s.describe(), s.twice()); }
    let r: &dyn Shape = &Sq(3.0);
    println!("{:?} {}", r, r.twice());
}
