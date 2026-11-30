//@ milestone: M6
//@ expect: E0505,E0597
// B-hunt: a Box<dyn Debug + 'a> log holding a borrow of a dropped String (G136)
use std::fmt::Debug;
struct Log<'a> { items: Vec<Box<dyn Debug + 'a>> }
impl<'a> Log<'a> { fn add<T: Debug + 'a>(&mut self, t: T) { self.items.push(Box::new(t)); } }
fn main() {
    let mut log = Log { items: Vec::new() };
    let s = String::from("x");
    log.add(&s);
    drop(s);
    println!("{}", log.items.len());
}
