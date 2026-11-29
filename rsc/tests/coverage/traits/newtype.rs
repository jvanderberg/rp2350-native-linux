//@ rank: 3
//@ item: the newtype pattern for Display on Vec<String>
//@ src: Book 19.2
use std::fmt;
struct Wrapper(Vec<String>);
impl fmt::Display for Wrapper {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "[{}]", self.0.join(", "))
    }
}
struct Meters(u32);
impl Meters { fn km(&self) -> f64 { self.0 as f64 / 1000.0 } }
fn main() {
    let w = Wrapper(vec![String::from("hello"), String::from("world")]);
    println!("w = {w} {}", Meters(1500).km());
}
