//@ rank: 2
//@ item: impl block on an enum
//@ src: Book 6.1
#[derive(Debug, Clone, Copy, PartialEq)]
enum Dir { N, E, S, W }
impl Dir {
    fn turn_right(self) -> Dir {
        match self { Dir::N => Dir::E, Dir::E => Dir::S, Dir::S => Dir::W, Dir::W => Dir::N }
    }
    fn delta(&self) -> (i32, i32) {
        match *self { Dir::N => (0, -1), Dir::E => (1, 0), Dir::S => (0, 1), Dir::W => (-1, 0) }
    }
    fn all() -> [Dir; 4] { [Dir::N, Dir::E, Dir::S, Dir::W] }
}
fn main() {
    let mut d = Dir::N;
    for _ in 0..5 { d = d.turn_right(); }
    println!("{:?} {:?} {}", d, d.delta(), Dir::all().len());
}
