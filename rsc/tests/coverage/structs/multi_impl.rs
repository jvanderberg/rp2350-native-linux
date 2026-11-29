//@ rank: 3
//@ item: several impl blocks for one type
//@ src: Book 5.3
struct Counter {
    n: u32,
}
impl Counter {
    fn new() -> Self {
        Counter { n: 0 }
    }
}
impl Counter {
    fn inc(&mut self) -> &mut Self {
        self.n += 1;
        self
    }
}
impl Counter {
    fn get(&self) -> u32 {
        self.n
    }
}
fn main() {
    let mut c = Counter::new();
    c.inc().inc().inc();
    println!("{}", c.get());
}
