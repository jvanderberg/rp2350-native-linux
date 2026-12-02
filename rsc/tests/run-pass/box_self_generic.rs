//@ milestone: M6
// G139: `self: Box<Self>` receivers (A's a05_generic)
//@ rank: 4
//@ item: `self: Box<Self>` through a generic T: Tr (Box<T>) and a default method
trait Shape { fn area(&self) -> u32; fn boxed_area(self: Box<Self>) -> u32 { self.area() + 1 } }
struct Sq(u32);
impl Shape for Sq { fn area(&self) -> u32 { self.0 * self.0 } }
fn total<T: Shape>(xs: Vec<Box<T>>) -> u32 { xs.into_iter().map(|b| b.boxed_area()).sum() }
fn main() {
    println!("{}", total(vec![Box::new(Sq(2)), Box::new(Sq(3))]));
    let d: Box<dyn Shape> = Box::new(Sq(4));
    println!("{}", d.boxed_area());
}
