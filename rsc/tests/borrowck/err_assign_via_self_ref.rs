//@ milestone: M3
//@ expect: E0594
// Assigning a field through `&self`.
struct C {
    n: i32,
}

impl C {
    fn reset(&self) {
        self.n = 0;
    }
}

fn main() {
    let c = C { n: 3 };
    c.reset();
    println!("{}", c.n);
}
