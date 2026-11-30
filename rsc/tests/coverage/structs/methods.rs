//@ rank: 1
//@ item: &self, &mut self, self methods
//@ src: Book 5.3
#[derive(Debug)]
struct Rectangle {
    width: u32,
    height: u32,
}
impl Rectangle {
    fn area(&self) -> u32 {
        self.width * self.height
    }
    fn can_hold(&self, other: &Rectangle) -> bool {
        self.width > other.width && self.height > other.height
    }
    fn scale(&mut self, k: u32) {
        self.width *= k;
        self.height *= k;
    }
    fn into_tuple(self) -> (u32, u32) {
        (self.width, self.height)
    }
}
fn main() {
    let mut r = Rectangle { width: 30, height: 50 };
    let small = Rectangle { width: 10, height: 40 };
    println!("{} {}", r.area(), r.can_hold(&small));
    r.scale(2);
    println!("{:?}", r.into_tuple());
}
