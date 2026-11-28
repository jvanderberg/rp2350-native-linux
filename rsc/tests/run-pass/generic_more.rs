//@ milestone: M5
// Generic fns and ADTs: lifetimes, fn pointers, recursion, methods with
// their own parameters, derives on generic types, std's Option.

fn longest<'a, T>(a: &'a [T], b: &'a [T]) -> &'a [T] {
    if a.len() >= b.len() { a } else { b }
}

fn count<T>(xs: &[T]) -> usize {
    if xs.is_empty() { 0 } else { 1 + count(&xs[1..]) }
}

fn apply<T, U>(f: fn(T) -> U, x: T) -> U {
    f(x)
}

fn double(x: i32) -> i32 { x * 2 }
fn id<T>(x: T) -> T { x }

#[derive(Clone, Copy, Debug, PartialEq)]
struct Pair<T> {
    a: T,
    b: T,
}

impl<T: Copy> Pair<T> {
    fn new(a: T, b: T) -> Self { Self { a, b } }
    fn both(a: T) -> Self { Self::new(a, a) }
    fn map<U>(self, f: fn(T) -> U) -> Pair<U> {
        Pair { a: f(self.a), b: f(self.b) }
    }
    fn get(&self, first: bool) -> T {
        if first { self.a } else { self.b }
    }
}

struct Wrap<T> {
    inner: T,
}

impl<T> Wrap<T> {
    fn get(&self) -> &T { &self.inner }
    fn into_inner(self) -> T { self.inner }
}

#[derive(Debug)]
enum Tree<T> {
    Leaf(T),
    Two(T, T),
}

fn or_default<T>(o: Option<T>, d: T) -> T {
    match o {
        Some(x) => x,
        None => d,
    }
}

fn first_some<T: Copy>(xs: &[Option<T>]) -> Option<T> {
    for i in 0..xs.len() {
        if let Some(v) = xs[i] {
            return Some(v);
        }
    }
    None
}

fn to_u64(x: u8) -> u64 { x as u64 + 1000 }

fn main() {
    let a = [1, 2, 3];
    let b = [4, 5];
    println!("{}", longest(&a, &b).len());
    println!("{}", count(&[true, false, true, true]));
    println!("{}", count::<u8>(&[]));
    println!("{}", apply(double, 21));
    println!("{}", apply(id::<&str>, "fnptr"));
    let f: fn(i64) -> i64 = id;
    println!("{}", f(-3));
    let p = Pair::new(1u8, 2u8);
    let q = p.map(to_u64);
    println!("{} {}", q.a, q.b);
    println!("{:?}", p);
    println!("{}", p == Pair::both(1));
    println!("{}", p.get(false));
    let w = Wrap { inner: Pair::new("x", "y") };
    println!("{}", w.get().b);
    let inner = w.into_inner();
    println!("{}", inner.a);
    let ww = Wrap { inner: Wrap { inner: 7u32 } };
    println!("{}", ww.get().get());
    println!("{:?}", Tree::Two(1, 2));
    println!("{:?}", Tree::Leaf("leaf"));
    println!("{}", or_default(Some(5), 0));
    println!("{}", or_default(None, 'z'));
    println!("{:?}", first_some(&[None, Some(3i16), Some(4)]));
    println!("{:?}", first_some::<bool>(&[None]));
    let m = Pair { a: 1.5, b: 2.5 }.map(id);
    println!("{} {}", m.a, m.b);
}
