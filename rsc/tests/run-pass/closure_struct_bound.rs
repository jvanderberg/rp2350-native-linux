//@ milestone: M6
// G22: a trait bound on a struct's, an enum's or an impl's type parameter
// (`struct Button<F: FnMut(i32)>`), checked where the type is built and
// used.
use std::fmt::Debug;

struct Button<F: FnMut(i32)> {
    on: F,
    n: i32,
}

impl<F: FnMut(i32)> Button<F> {
    fn new(on: F) -> Self {
        Button { on, n: 0 }
    }
    fn click(&mut self) {
        self.n += 1;
        (self.on)(self.n)
    }
}

struct Pair<T: Clone + Debug, U>
where
    U: Debug,
{
    a: T,
    b: U,
}

impl<T: Clone + Debug, U: Debug> Pair<T, U> {
    fn show(&self) -> String {
        format!("{:?}/{:?}", self.a.clone(), self.b)
    }
}

enum Shape<N: Copy + Into<f64>> {
    Sq(N),
    Rect(N, N),
}

fn area<N: Copy + Into<f64>>(s: &Shape<N>) -> f64 {
    match s {
        Shape::Sq(a) => (*a).into() * (*a).into(),
        Shape::Rect(a, b) => (*a).into() * (*b).into(),
    }
}

struct Lazy<T, F: FnOnce() -> T> {
    f: Option<F>,
    v: Option<T>,
}

impl<T: Copy, F: FnOnce() -> T> Lazy<T, F> {
    fn get(&mut self) -> T {
        if let Some(f) = self.f.take() {
            self.v = Some(f());
        }
        self.v.unwrap()
    }
}

struct Wrap<I: Iterator>(I);

impl<I: Iterator> Drop for Wrap<I> {
    fn drop(&mut self) {
        println!("drop Wrap");
    }
}

fn main() {
    // the closure's parameter from the struct's bound, as rustc
    let mut seen = Vec::new();
    {
        let mut b = Button { on: |k| seen.push(k), n: 10 };
        b.click();
    }
    println!("{:?}", seen);
    let mut l = Lazy { f: Some(|| 7 * 6), v: None };
    println!("{} {}", l.get(), l.get());
    let mut w = Wrap(0..3);
    println!("{:?}", w.0.next());
    let mut total = 0;
    {
        let mut b = Button::new(|k| total += k);
        b.click();
        b.click();
        b.click();
    }
    println!("{}", total);
    let p = Pair { a: vec![1, 2], b: "x" };
    println!("{}", p.show());
    println!("{} {}", area(&Shape::Sq(3u8)), area(&Shape::Rect(2.5f32, 2.0)));
}
