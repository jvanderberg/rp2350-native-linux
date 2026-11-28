//@ milestone: M5
//@ expect: accept
// Generic functions and methods with references through T: each result
// borrows only what it should, so later uses of the rest are fine.
struct Wrap<T> {
    inner: T,
}

impl<T> Wrap<T> {
    fn get(&self) -> &T {
        &self.inner
    }
    fn get_mut(&mut self) -> &mut T {
        &mut self.inner
    }
    fn into_inner(self) -> T {
        self.inner
    }
}

fn id<T>(x: T) -> T {
    x
}

fn pick<T>(first: bool, a: T, b: T) -> T {
    if first { a } else { b }
}

fn longest<'a, T>(a: &'a [T], b: &'a [T]) -> &'a [T] {
    if a.len() >= b.len() { a } else { b }
}

fn main() {
    let mut x = 1;
    let r = id(&mut x);
    *r += 1;
    let y = 10;
    let s = pick(true, &x, &y);
    println!("{}", s);
    let mut w = Wrap { inner: 5 };
    *w.get_mut() += 1;
    let g = w.get();
    println!("{}", g);
    let v = w.into_inner();
    let a = [1, 2, 3];
    let b = [4, 5];
    println!("{} {}", v, longest(&a, &b).len());
    let ws = Wrap { inner: &a };
    let inner = ws.into_inner();
    println!("{}", inner.len());
}
