//@ rank: 1
//@ item: let (a, b) = .., struct destructuring in let
//@ src: Book 18.3
struct Point { x: i32, y: i32 }
fn main() {
    let (a, b, c) = (1, "two", 3.0);
    println!("{a} {b} {c}");
    let p = Point { x: 0, y: 7 };
    let Point { x, y } = p;
    println!("{x} {y}");
    let Point { x: px, y: py } = Point { x: 5, y: 6 };
    println!("{px} {py}");
    let ((f, g), h) = ((1, 2), [3, 4]);
    println!("{f} {g} {:?}", h);
}
