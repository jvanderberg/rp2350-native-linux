//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/borrowck/borrowck-rvalues-mutable.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
struct Counter {
    value: usize
}

impl Counter {
    fn new(v: usize) -> Counter {
        Counter {value: v}
    }

    fn inc<'a>(&'a mut self) -> &'a mut Counter {
        self.value += 1;
        self
    }

    fn get(&self) -> usize {
        self.value
    }

    fn get_and_inc(&mut self) -> usize {
        let v = self.value;
        self.value += 1;
        v
    }
}

pub fn main() {
    let v = Counter::new(22).get_and_inc();
    assert_eq!(v, 22);

    let v = Counter::new(22).inc().inc().get();
    assert_eq!(v, 24);
}
