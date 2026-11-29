//@ milestone: M6
// G10: an impl whose parameter only an associated type binds (`T` in
// `I: DoubleEndedIterator<Item = &'a T>`) with a Copy bound on it: the
// supertrait `Iterator` impl's projection keeps the Copy bits.
struct MyCopied<I> {
    it: I,
}
impl<'a, T: Copy + 'a, I: Iterator<Item = &'a T>> Iterator for MyCopied<I> {
    type Item = T;
    fn next(&mut self) -> Option<T> {
        self.it.next().copied()
    }
}
impl<'a, T: Copy + 'a, I: DoubleEndedIterator<Item = &'a T>> DoubleEndedIterator for MyCopied<I> {
    fn next_back(&mut self) -> Option<T> {
        self.it.next_back().copied()
    }
}
struct MyCloned<I> {
    it: I,
}
impl<'a, T: Clone + 'a, I: Iterator<Item = &'a T>> Iterator for MyCloned<I> {
    type Item = T;
    fn next(&mut self) -> Option<T> {
        match self.it.next() {
            Some(x) => Some(x.clone()),
            None => None,
        }
    }
}
impl<'a, T: Clone + 'a, I: DoubleEndedIterator<Item = &'a T>> DoubleEndedIterator for MyCloned<I> {
    fn next_back(&mut self) -> Option<T> {
        match self.it.next_back() {
            Some(x) => Some(x.clone()),
            None => None,
        }
    }
}
fn main() {
    let v = [1u8, 2, 3];
    let mut c = MyCopied { it: v.iter() };
    println!("{:?} {:?} {:?}", c.next(), c.next_back(), c.next());
    let s = [String::from("a"), String::from("b")];
    let mut d = MyCloned { it: s.iter() };
    println!("{:?} {:?} {:?}", d.next_back(), d.next(), d.next());
    let r: Vec<u8> = MyCopied { it: v.iter() }.rev().collect();
    println!("{:?}", r);
}
