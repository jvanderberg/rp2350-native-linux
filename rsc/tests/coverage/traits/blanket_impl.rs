//@ rank: 3
//@ item: impl<T: Display> MyTrait for T
//@ src: Book 10.2
use std::fmt::Display;
trait Describe { fn describe(&self) -> String; }
impl<T: Display> Describe for T {
    fn describe(&self) -> String { format!("<<{}>>", self) }
}
fn main() {
    println!("{} {} {}", 5.describe(), "x".describe(), 'c'.describe());
}
