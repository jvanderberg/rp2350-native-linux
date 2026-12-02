//@ milestone: M6
// `#[derive(Hash)]` (contract 3.3): a struct's fields in order, an enum's
// discriminant first (as an isize), generic ADTs (their parameters Hash),
// nested derived types; seen through a Hasher that records each write.
use std::hash::{Hash, Hasher};

struct Rec(Vec<u8>);
impl Hasher for Rec {
    fn finish(&self) -> u64 { self.0.len() as u64 }
    fn write(&mut self, bytes: &[u8]) { self.0.extend_from_slice(bytes); }
}

#[derive(Hash)]
struct P { x: u8, y: u16, ok: bool }
#[derive(Hash)]
enum Shape { Dot, Line(u8, u8), Box { w: u32, p: P } }
#[derive(Hash)]
struct W<T> { t: T, n: u8 }
#[derive(Hash)]
struct Unit;

fn show<T: Hash>(v: &T) {
    let mut r = Rec(Vec::new());
    v.hash(&mut r);
    println!("{:?} {}", r.0, r.finish());
}
fn main() {
    show(&P { x: 1, y: 515, ok: true });
    show(&Shape::Dot);
    show(&Shape::Line(7, 8));
    show(&Shape::Box { w: 9, p: P { x: 2, y: 3, ok: false } });
    show(&W { t: 'a', n: 4 });
    show(&W { t: Some(5u8), n: 6 });
    show(&W { t: (1u8, -1i8), n: 0 });
    show(&Unit);
    let mut r = Rec(Vec::new());
    P { x: 3, y: 0, ok: true }.hash(&mut r);
    Hash::hash(&Shape::Line(1, 2), &mut r);
    println!("{:?}", r.0);
}
