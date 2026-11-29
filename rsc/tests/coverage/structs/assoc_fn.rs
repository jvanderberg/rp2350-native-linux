//@ rank: 1
//@ item: Self::new constructors, Self in an impl
//@ src: Book 5.3
#[derive(Debug)]
struct Rectangle {
    width: u32,
    height: u32,
}
impl Rectangle {
    const UNIT: u32 = 1;
    fn new(width: u32, height: u32) -> Self {
        Self { width, height }
    }
    fn square(size: u32) -> Self {
        Self::new(size, size)
    }
    fn unit() -> Rectangle {
        Rectangle::square(Self::UNIT)
    }
}
fn main() {
    println!("{:?}", Rectangle::new(2, 3));
    println!("{:?} {:?}", Rectangle::square(4), Rectangle::unit());
}
