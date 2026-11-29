//@ rank: 2
//@ item: &dyn Trait params
//@ src: Book 17.2
trait Shape { fn area(&self) -> f64; fn name(&self) -> String { "shape".into() } }
struct Sq(f64);
struct Circ(f64);
impl Shape for Sq { fn area(&self) -> f64 { self.0 * self.0 } fn name(&self) -> String { "sq".into() } }
impl Shape for Circ { fn area(&self) -> f64 { 3.0 * self.0 * self.0 } }
fn describe(s: &dyn Shape) -> String { format!("{} {}", s.name(), s.area()) }
fn main() {
    let a = Sq(2.0);
    let b = Circ(1.0);
    println!("{} | {}", describe(&a), describe(&b));
    let shapes: [&dyn Shape; 2] = [&a, &b];
    let total: f64 = shapes.iter().map(|s| s.area()).sum();
    println!("{total}");
}
