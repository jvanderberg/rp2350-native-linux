//@ milestone: M5
//@ expect: E0502
// A reference a trait method returns borrows its receiver: mutating it
// while the reference is live is an error.
trait Counter {
    fn get(&self) -> &u32;
    fn bump(&mut self, by: u32);
}

struct C {
    n: u32,
}

impl Counter for C {
    fn get(&self) -> &u32 {
        &self.n
    }
    fn bump(&mut self, by: u32) {
        self.n += by;
    }
}

fn main() {
    let mut c = C { n: 1 };
    let r = c.get();
    c.bump(1);
    println!("{}", r);
}
