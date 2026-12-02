//@ milestone: M3
//@ expect: E0596
// Calling a `&mut self` method on an immutable binding.
struct C {
    n: i32,
}

impl C {
    fn inc(&mut self) {
        self.n += 1;
    }
}

fn main() {
    let c = C { n: 0 };
    c.inc();
    println!("{}", c.n);
}
