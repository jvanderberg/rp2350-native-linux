//@ rank: 2
//@ item: use Shape::* / use self::Dir::{Up, Down}
//@ src: RBE 3.2.1
#[derive(Debug, Clone, Copy)]
enum Shape { Circle, Square, Tri }
use Shape::*;
mod dirs {
    #[derive(Debug)]
    pub enum Dir { Up, Down }
}
use self::dirs::Dir::{Down, Up};
fn sides(s: Shape) -> u32 {
    match s { Circle => 0, Square => 4, Tri => 3 }
}
fn main() {
    println!("{} {} {}", sides(Circle), sides(Square), sides(Tri));
    println!("{:?} {:?}", Up, Down);
}
