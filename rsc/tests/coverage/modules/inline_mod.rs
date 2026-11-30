//@ rank: 2
//@ item: mod m { pub fn f() }, m::f()
//@ src: Book 7.2
mod geometry {
    pub fn area(w: f64, h: f64) -> f64 { w * h }
    pub mod shapes {
        pub fn square(s: f64) -> f64 { super::area(s, s) }
    }
    fn private() -> i32 { 1 }
    pub fn uses_private() -> i32 { private() + 1 }
}
fn main() {
    println!("{} {} {}", geometry::area(2.0, 3.0), geometry::shapes::square(4.0), geometry::uses_private());
}
