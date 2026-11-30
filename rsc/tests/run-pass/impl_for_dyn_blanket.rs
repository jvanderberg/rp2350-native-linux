//@ milestone: M6
// G133: `impl Describe for dyn Shape` beside a blanket `impl<T: Shape>
// Describe for T` (Sized in rustc): no E0119, and at a dyn the exact impl wins.
trait Shape { fn area(&self) -> u32; }
struct Sq(u32);
impl Shape for Sq { fn area(&self) -> u32 { self.0 * self.0 } }
trait Describe { fn describe(&self) -> String; }
impl<T: Shape> Describe for T {
    fn describe(&self) -> String { format!("sized {}", self.area()) }
}
impl Describe for dyn Shape {
    fn describe(&self) -> String { format!("dyn {}", self.area()) }
}
fn generic<D: Describe + ?Sized>(d: &D) -> String { d.describe() }
fn main() {
    let s = Sq(2);
    let d: &dyn Shape = &s;
    let b: Box<dyn Shape> = Box::new(Sq(3));
    println!("{} | {} | {}", s.describe(), d.describe(), b.describe());
    println!("{} | {}", generic(&s), generic(d));
}
