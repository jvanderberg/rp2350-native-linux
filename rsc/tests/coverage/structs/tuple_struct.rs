//@ rank: 2
//@ item: tuple structs and newtypes, .0
//@ src: Book 5.1
#[derive(Debug, Clone, Copy, PartialEq)]
struct Color(i32, i32, i32);
struct Meters(f64);
fn main() {
    let black = Color(0, 0, 0);
    let mut white = Color(255, 255, 255);
    white.1 = 254;
    let Color(r, g, b) = white;
    println!("{:?} {} {} {} {}", black, r, g, b, black == white);
    let m = Meters(3.5);
    println!("{}", m.0 * 2.0);
}
