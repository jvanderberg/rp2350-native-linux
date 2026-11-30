//@ rank: 1
//@ item: struct Point<T> with impl<T> and impl Point<f64>
//@ src: Book 10.1
#[derive(Debug)]
struct Point<T> { x: T, y: T }
impl<T> Point<T> {
    fn x(&self) -> &T { &self.x }
}
impl Point<f64> {
    fn dist(&self) -> f64 { (self.x * self.x + self.y * self.y) }
}
struct Mixed<X1, Y1> { x: X1, y: Y1 }
impl<X1, Y1> Mixed<X1, Y1> {
    fn mixup<X2, Y2>(self, other: Mixed<X2, Y2>) -> Mixed<X1, Y2> { Mixed { x: self.x, y: other.y } }
}
fn main() {
    let p = Point { x: 5, y: 10 };
    let f = Point { x: 3.0, y: 4.0 };
    println!("{} {:?} {}", p.x(), p, f.dist());
    let m = Mixed { x: 5, y: 10.4 }.mixup(Mixed { x: "Hello", y: 'c' });
    println!("{} {}", m.x, m.y);
}
