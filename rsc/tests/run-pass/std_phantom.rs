//@ milestone: M6
//@ std-lite: oracle-only
// G175: std::marker::PhantomData (P's g175-phantom test, RBE 16.8): a unit
// marker in a derived Clone/Copy/PartialEq struct, `PhantomData<&'a T>`,
// a `?Sized` argument, Default, its size (0), and PhantomData<String>'s
// own Copy, Eq, Ord and Hash.
use std::collections::HashSet;
use std::marker::PhantomData;
#[derive(Debug, Clone, Copy, PartialEq)]
struct Meters;
#[derive(Debug, Clone, Copy)]
struct Feet;
#[derive(Clone, Copy, PartialEq)]
struct Length<U> { v: f64, unit: PhantomData<U> }
impl<U> Length<U> {
    fn new(v: f64) -> Self { Length { v, unit: PhantomData } }
    fn add(self, o: Length<U>) -> Length<U> { Length::new(self.v + o.v) }
}
struct Id<'a, T> { n: u32, _l: PhantomData<&'a T> }
struct Tagged<T: ?Sized> { n: u8, _t: PhantomData<T> }
fn main() {
    let a: Length<Meters> = Length::new(1.5);
    let b = a.add(Length::new(2.0));
    let f: Length<Feet> = Length::new(3.0);
    let c = b;
    println!("{} {} {} {}", b.v, f.v, c == b, std::mem::size_of::<Length<Meters>>());
    let x = 5u8;
    let i: Id<u8> = Id { n: x as u32, _l: PhantomData };
    let t: Tagged<str> = Tagged { n: 2, _t: PhantomData::default() };
    println!("{} {} {}", i.n, t.n, std::mem::size_of::<PhantomData<String>>());
    let p: PhantomData<String> = PhantomData;
    let q = p;
    let mut h = HashSet::new();
    h.insert(p);
    h.insert(q);
    println!("{} {:?} {:?} {}", p == q, p.cmp(&q), p.partial_cmp(&q), h.len());
}
