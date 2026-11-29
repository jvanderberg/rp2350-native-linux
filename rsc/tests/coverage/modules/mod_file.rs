//@ rank: 2
//@ item: mod helper; in a second file
//@ src: Book 7.5
mod helper;
use helper::{double, Point};
fn main() {
    let p = Point::new(2, 3);
    println!("{} {} {}", double(21), p.sum(), helper::NAME);
}
