//@ milestone: M5
fn id<T>(x: T) -> T { x }

fn first<A, B>(p: (A, B)) -> A { p.0 }

struct Pair<T> { a: T, b: T }

impl<T> Pair<T> {
    fn new(a: T, b: T) -> Pair<T> { Pair { a, b } }
    fn swap(self) -> Pair<T> { Pair { a: self.b, b: self.a } }
    fn first(&self) -> &T { &self.a }
}

fn dup<T: Copy>(x: T) -> (T, T) { (x, x) }

enum Maybe<T> { Just(T), Nothing }

fn unwrap_or<T>(m: Maybe<T>, d: T) -> T {
    match m { Maybe::Just(x) => x, Maybe::Nothing => d }
}

fn twice<T: Copy>(x: T) -> (T, T) { dup(x) }

fn main() {
    let a = id(5);
    let b = id::<u8>(7);
    let s = id("hi");
    println!("{} {} {}", a, b, s);
    println!("{}", first((1u16, true)));
    let p = Pair::new(1, 2).swap();
    println!("{} {}", p.a, p.b);
    println!("{}", p.first());
    let q = Pair::<&str>::new("x", "y");
    println!("{}", q.first());
    let (x, y) = dup(3i64);
    println!("{} {}", x, y);
    println!("{}", unwrap_or(Maybe::Just(9), 0));
    println!("{}", unwrap_or(Maybe::Nothing, 4));
    let t = twice(2.5);
    println!("{} {}", t.0, t.1);
}
