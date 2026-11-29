//@ rank: 1
//@ item: #[derive(PartialEq, Eq)], == on structs and enums
//@ src: Book C
#[derive(Debug, PartialEq, Eq)]
struct P { a: i32, b: String }
#[derive(Debug, PartialEq)]
enum Shape { Circle(f64), Rect { w: f64, h: f64 }, Empty }
fn main() {
    let x = P { a: 1, b: "s".into() };
    let y = P { a: 1, b: "s".into() };
    println!("{} {}", x == y, x != P { a: 2, b: "s".into() });
    println!("{} {}", Shape::Circle(1.0) == Shape::Circle(1.0), Shape::Rect { w: 1.0, h: 2.0 } == Shape::Empty);
    println!("{}", vec![Shape::Empty] == vec![Shape::Empty]);
}
