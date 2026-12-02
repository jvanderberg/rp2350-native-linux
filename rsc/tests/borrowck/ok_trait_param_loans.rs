//@ milestone: M5
//@ expect: accept
// Loans through trait methods on a type parameter: a returned reference
// borrows only its receiver, two shared ones coexist, and a mutable call
// whose argument reads the receiver first is a two-phase borrow.
trait Store {
    fn get(&self) -> &i32;
    fn len(&self) -> usize;
    fn set(&mut self, n: usize);
    fn pick<'a>(&'a self, other: &'a i32) -> &'a i32;
}

struct S {
    v: i32,
    n: usize,
}

impl Store for S {
    fn get(&self) -> &i32 {
        &self.v
    }
    fn len(&self) -> usize {
        self.n
    }
    fn set(&mut self, n: usize) {
        self.n = n;
    }
    fn pick<'a>(&'a self, other: &'a i32) -> &'a i32 {
        if self.v > *other { &self.v } else { other }
    }
}

fn use_store<T: Store>(x: &mut T, y: &T) -> i32 {
    let a = x.get();
    let b = y.get();
    let s = *a + *b;
    x.set(x.len() + 1);
    let k = 7;
    let p = y.pick(&k);
    s + *p + *x.get()
}

fn main() {
    let mut s = S { v: 1, n: 0 };
    let t = S { v: 2, n: 0 };
    println!("{}", use_store(&mut s, &t));
    println!("{}", s.len());
}
