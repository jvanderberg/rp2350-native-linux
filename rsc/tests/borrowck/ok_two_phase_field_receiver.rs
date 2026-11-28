//@ milestone: M3
//@ expect: accept
// Two-phase borrow of a field receiver whose argument reads another field.
struct Inner {
    n: i32,
}

impl Inner {
    fn add(&mut self, k: i32) {
        self.n += k;
    }
}

struct Outer {
    inner: Inner,
    step: i32,
}

impl Outer {
    fn go(&mut self) {
        self.inner.add(self.step);
        self.inner.add(self.inner.n);
    }
}

fn main() {
    let mut o = Outer { inner: Inner { n: 1 }, step: 2 };
    o.go();
    println!("{}", o.inner.n);
}
