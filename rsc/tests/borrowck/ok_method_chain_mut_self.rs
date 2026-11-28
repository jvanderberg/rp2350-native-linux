//@ milestone: M3
//@ expect: accept
// Methods on `&mut self` calling each other and returning values.
struct Counter {
    n: u32,
    steps: u32,
}

impl Counter {
    fn tick(&mut self) -> u32 {
        self.n += 1;
        self.note();
        self.n
    }
    fn note(&mut self) {
        self.steps += 1;
    }
    fn twice(&mut self) -> u32 {
        let a = self.tick();
        let b = self.tick();
        a + b
    }
}

fn main() {
    let mut c = Counter { n: 0, steps: 0 };
    let t = c.twice();
    println!("{} {} {}", t, c.n, c.steps);
}
