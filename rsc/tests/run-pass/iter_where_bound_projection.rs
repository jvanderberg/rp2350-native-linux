//@ milestone: M6
// G115: `where U::IntoIter: DoubleEndedIterator` beside `U: IntoIterator`:
// the where-bound's (Iterator's) Item is IntoIterator's
// `IntoIter: Iterator<Item = Self::Item>`, `U::Item`, not a fresh type.
struct Fm<U: IntoIterator> { front: Option<U::IntoIter>, back: Option<U::IntoIter> }
impl<U: IntoIterator> Fm<U> where U::IntoIter: DoubleEndedIterator {
    fn c(&mut self) -> Option<U::Item> {
        if let Some(it) = &mut self.back { if let Some(x) = it.next_back() { return Some(x); } }
        None
    }
    fn f(&mut self) -> Option<U::Item> { self.front.as_mut()?.next() }
}
fn mk(v: Vec<u8>, w: Vec<u8>) -> Fm<Vec<u8>> { Fm { front: Some(v.into_iter()), back: Some(w.into_iter()) } }
fn main() {
    let mut f = mk(vec![1u8, 2], vec![7u8, 8, 9]);
    println!("{:?} {:?} {:?} {:?}", f.c(), f.c(), f.f(), f.f());
    let mut g: Fm<Vec<String>> = Fm { front: None, back: Some(vec![String::from("a")].into_iter()) };
    println!("{:?} {:?} {:?}", g.c(), g.c(), g.f());
}
