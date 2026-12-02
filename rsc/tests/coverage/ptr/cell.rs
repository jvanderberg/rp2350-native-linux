//@ rank: 3
//@ item: Cell get, set
//@ src: std
use std::cell::Cell;
struct Counter { hits: Cell<u32> }
impl Counter {
    fn hit(&self) { self.hits.set(self.hits.get() + 1); }
}
fn main() {
    let c = Counter { hits: Cell::new(0) };
    c.hit();
    c.hit();
    let x = Cell::new(5);
    let old = x.replace(7);
    println!("{} {old} {} {:?}", c.hits.get(), x.get(), x);
}
