//@ milestone: M5
//@ expect: E0502
// A reference a trait method returns on a type parameter borrows the
// receiver: a mutable call while it is live is an error.
trait Store {
    fn get(&self) -> &i32;
    fn set(&mut self, n: usize);
}

struct S {
    v: i32,
}

impl Store for S {
    fn get(&self) -> &i32 {
        &self.v
    }
    fn set(&mut self, n: usize) {
        self.v = n as i32;
    }
}

fn f<T: Store>(x: &mut T) -> i32 {
    let r = x.get();
    x.set(1);
    *r
}

fn main() {
    let mut s = S { v: 1 };
    println!("{}", f(&mut s));
}
