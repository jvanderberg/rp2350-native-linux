//@ rank: 2
//@ item: impl Add for Point
//@ src: Book 19.2
use std::ops::Add;
#[derive(Debug, Copy, Clone, PartialEq)]
struct Point { x: i32, y: i32 }
impl Add for Point {
    type Output = Point;
    fn add(self, other: Point) -> Point { Point { x: self.x + other.x, y: self.y + other.y } }
}
fn main() {
    let p = Point { x: 1, y: 0 } + Point { x: 2, y: 3 };
    println!("{:?} {}", p, p == Point { x: 3, y: 3 });
    let pts = [Point { x: 1, y: 1 }; 3];
    let s = pts.iter().fold(Point { x: 0, y: 0 }, |a, &b| a + b);
    println!("{:?}", s);
}
