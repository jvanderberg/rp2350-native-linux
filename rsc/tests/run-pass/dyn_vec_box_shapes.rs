//@ milestone: M6
// 3.4.12: a two-method trait over three types, kept in a Vec<Box<dyn Shape>>
// and called through the vtable.
trait Shape {
    fn area(&self) -> u32;
    fn name(&self) -> String;
}
struct Sq(u32);
struct Rect { w: u32, h: u32 }
struct Tri { b: u32, h: u32, label: String }
impl Shape for Sq {
    fn area(&self) -> u32 { self.0 * self.0 }
    fn name(&self) -> String { String::from("square") }
}
impl Shape for Rect {
    fn area(&self) -> u32 { self.w * self.h }
    fn name(&self) -> String { format!("rect {}x{}", self.w, self.h) }
}
impl Shape for Tri {
    fn area(&self) -> u32 { self.b * self.h / 2 }
    fn name(&self) -> String { self.label.clone() }
}
fn main() {
    let mut v: Vec<Box<dyn Shape>> = Vec::new();
    v.push(Box::new(Sq(3)));
    v.push(Box::new(Rect { w: 2, h: 5 }));
    v.push(Box::new(Tri { b: 4, h: 3, label: String::from("tri") }));
    let mut total = 0;
    for s in v.iter() {
        println!("{}: {}", s.name(), s.area());
        total += s.area();
    }
    let big: Vec<String> = v.iter().filter(|s| s.area() > 6).map(|s| s.name()).collect();
    println!("total {} big {:?} len {}", total, big, v.len());
}
