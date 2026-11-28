//@ milestone: M5
//@ expect: accept
// Trait methods through `&self` and `&mut self`, in a generic body and on
// a concrete type: borrows end before the next mutation.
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

fn twice<T: Counter>(x: &mut T) -> u32 {
    let a = *x.get();
    x.bump(a);
    let b = *x.get();
    x.bump(b);
    *x.get()
}

fn main() {
    let mut c = C { n: 1 };
    let v = *c.get();
    c.bump(v);
    println!("{}", twice(&mut c));
}
