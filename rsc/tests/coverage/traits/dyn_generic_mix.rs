//@ rank: 3
//@ item: a generic fn over T: ?Sized + Trait called with a dyn
//@ src: std
use std::fmt::Display;
trait Speak { fn speak(&self) -> String; }
struct Cat;
impl Speak for Cat { fn speak(&self) -> String { "meow".into() } }
fn twice<T: Speak + ?Sized>(t: &T) -> String { format!("{0} {0}", t.speak()) }
fn show_all(items: &[Box<dyn Display>]) -> String {
    items.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(",")
}
fn main() {
    let b: Box<dyn Speak> = Box::new(Cat);
    println!("{} {}", twice(&Cat), twice(b.as_ref()));
    println!("{}", show_all(&[Box::new(1), Box::new("s"), Box::new(2.5)]));
}
