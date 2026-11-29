//@ rank: 3
//@ item: associated consts in traits and impls
//@ src: RBE 16.4
trait Shape {
    const SIDES: u32;
    const NAME: &'static str = "shape";
    fn sides(&self) -> u32 { Self::SIDES }
}
struct Tri;
struct Sq;
impl Shape for Tri { const SIDES: u32 = 3; }
impl Shape for Sq { const SIDES: u32 = 4; const NAME: &'static str = "square"; }
struct Limits;
impl Limits { const MAX: i32 = 99; }
fn main() {
    println!("{} {} {} {} {}", Tri.sides(), Sq::SIDES, Tri::NAME, Sq::NAME, Limits::MAX);
}
