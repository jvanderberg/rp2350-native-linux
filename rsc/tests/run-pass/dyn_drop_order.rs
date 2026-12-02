//@ milestone: M6
// 3.4.12: values dropped through the vtable's drop slot: a Box<dyn> going
// out of scope, overwritten, and in a Vec (order and count printed); a
// type without drop glue beside them.
use std::cell::Cell;
trait Tr { fn id(&self) -> u32; }
struct Loud<'a> { id: u32, log: &'a Cell<u32> }
impl<'a> Drop for Loud<'a> {
    fn drop(&mut self) { println!("drop {}", self.id); self.log.set(self.log.get() + 1); }
}
impl<'a> Tr for Loud<'a> { fn id(&self) -> u32 { self.id } }
struct Quiet(u32);
impl Tr for Quiet { fn id(&self) -> u32 { self.0 } }
struct Pair { a: Box<dyn Tr>, b: String }
impl Tr for Pair { fn id(&self) -> u32 { self.a.id() + self.b.len() as u32 } }
fn main() {
    let log = Cell::new(0);
    {
        let a: Box<dyn Tr + '_> = Box::new(Loud { id: 1, log: &log });
        println!("a {}", a.id());
    }
    let mut b: Box<dyn Tr + '_> = Box::new(Loud { id: 2, log: &log });
    println!("b0 {}", b.id());
    b = Box::new(Loud { id: 3, log: &log });
    println!("b {}", b.id());
    let v: Vec<Box<dyn Tr + '_>> = vec![Box::new(Loud { id: 4, log: &log }), Box::new(Quiet(5)), Box::new(Loud { id: 6, log: &log })];
    println!("v {}", v.iter().map(|x| x.id()).sum::<u32>());
    drop(v);
    let p: Box<dyn Tr> = Box::new(Pair { a: Box::new(Quiet(7)), b: String::from("xy") });
    println!("p {} dropped {}", p.id(), log.get());
    drop(b);
    println!("end {}", log.get());
}
