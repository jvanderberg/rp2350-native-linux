//@ milestone: M3
//@ expect: E0499
// Two-phase borrows don't allow a mutable borrow in the arguments.
struct C {
    n: i32,
}

impl C {
    fn add(&mut self, k: i32) {
        self.n += k;
    }
    fn bump(&mut self) -> i32 {
        self.n += 1;
        self.n
    }
}

fn main() {
    let mut c = C { n: 0 };
    c.add(c.bump());
    println!("{}", c.n);
}
