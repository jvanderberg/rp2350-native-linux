//@ milestone: M3
//@ expect: accept
// Two-phase borrows: a `&mut self` method whose argument reads `self`.
struct Acc {
    total: i32,
}

impl Acc {
    fn add(&mut self, v: i32) {
        self.total += v;
    }
    fn get(&self) -> i32 {
        self.total
    }
    fn double(&mut self) {
        self.add(self.get());
    }
}

fn main() {
    let mut a = Acc { total: 3 };
    a.double();
    a.add(a.get() + a.get());
    println!("{}", a.total);
}
