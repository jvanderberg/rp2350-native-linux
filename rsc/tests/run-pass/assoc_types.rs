//@ milestone: M5
// Associated types: declared in a trait, given by impls, named as
// `Self::Unit`, `S::Unit`, `<T as Tr>::Unit`, bound with `Shape<Unit = u32>`,
// inherited by a subtrait, and bounded in a where clause.
trait Shape {
    type Unit;
    fn area(&self) -> Self::Unit;
    fn name(&self) -> &'static str { "shape" }
}
struct Sq(u32);
struct Ci(f64);
impl Shape for Sq {
    type Unit = u32;
    fn area(&self) -> u32 { self.0 * self.0 }
}
impl Shape for Ci {
    type Unit = f64;
    fn area(&self) -> Self::Unit { self.0 * self.0 * 3.0 }
    fn name(&self) -> &'static str { "circle" }
}
trait Named: Shape {
    fn label(&self) -> Self::Unit;
}
impl Named for Sq {
    fn label(&self) -> u32 { self.area() + 1 }
}
fn total<S: Shape<Unit = u32>>(xs: &[S]) -> u32 {
    let mut t = 0;
    for i in 0..xs.len() { t += xs[i].area(); }
    t
}
fn first<S: Shape>(s: &S) -> S::Unit { s.area() }
fn lab<N: Named>(n: &N) -> <N as Shape>::Unit where N::Unit: Copy { n.label() }
fn main() {
    println!("{} {}", total(&[Sq(2), Sq(3)]), first(&Ci(1.0)));
    let x: <Sq as Shape>::Unit = first(&Sq(4));
    println!("{} {} {}", x, Ci(2.0).name(), lab(&Sq(5)));
}
