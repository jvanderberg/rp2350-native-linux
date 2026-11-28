//@ milestone: M5
//@ expect: E0382
// A trait method with its own type parameter takes it by value: passing
// the same non-Copy value twice is a use after move.
trait Sink {
    fn put<U>(&mut self, u: U) -> u32;
}

struct Count {
    n: u32,
}

impl Sink for Count {
    fn put<U>(&mut self, _u: U) -> u32 {
        self.n += 1;
        self.n
    }
}

struct Tok {
    id: u32,
}

fn f<T: Sink>(s: &mut T, t: Tok) -> u32 {
    s.put(t);
    s.put(t)
}

fn main() {
    let mut c = Count { n: 0 };
    println!("{}", f(&mut c, Tok { id: 1 }));
}
