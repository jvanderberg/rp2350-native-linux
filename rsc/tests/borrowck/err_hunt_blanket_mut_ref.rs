//@ milestone: M6
//@ expect: E0502
// B-hunt: a blanket impl for &mut T used after a shared use of its referent (G134)
trait Shape { fn area(&self) -> i32; }
struct Sq { s: i32 }
impl Shape for Sq { fn area(&self) -> i32 { self.s } }
trait Total { fn total(&self) -> i32; }
impl<T: Shape + ?Sized> Total for &mut T { fn total(&self) -> i32 { (**self).area() } }
fn main() {
    let mut sq = Sq { s: 4 };
    let m = &mut sq;
    let a = sq.area();
    println!("{} {}", m.total(), a);
}
