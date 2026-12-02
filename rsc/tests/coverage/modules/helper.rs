pub const NAME: &str = "helper";
pub fn double(x: i32) -> i32 {
    x * 2
}
pub struct Point {
    x: i32,
    y: i32,
}
impl Point {
    pub fn new(x: i32, y: i32) -> Self {
        Point { x, y }
    }
    pub fn sum(&self) -> i32 {
        self.x + self.y
    }
}
