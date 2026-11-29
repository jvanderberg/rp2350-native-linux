//@ milestone: M6
// G5: core's adapter impl shapes: `B: Iterator<Item = A::Item>` (Chain) and
// `F: FnMut(I::Item) -> B` (Map), bounds naming another parameter's projection.
struct Ch<A, B> { a: Option<A>, b: B }
impl<A: Iterator, B: Iterator<Item = A::Item>> Iterator for Ch<A, B> {
    type Item = A::Item;
    fn next(&mut self) -> Option<A::Item> {
        if let Some(a) = &mut self.a { match a.next() { Some(x) => return Some(x), None => self.a = None } }
        self.b.next()
    }
}
struct M<I, F> { it: I, f: F }
impl<B, I: Iterator, F: FnMut(I::Item) -> B> Iterator for M<I, F> {
    type Item = B;
    fn next(&mut self) -> Option<B> { match self.it.next() { Some(x) => Some((self.f)(x)), None => None } }
}
fn main() {
    let c = Ch { a: Some(0..2u8), b: vec![7u8].into_iter() };
    let v: Vec<u8> = c.collect(); println!("{:?}", v);
    let m = M { it: 1..4u32, f: |x| x * 3 };
    let s: u32 = m.sum(); println!("{}", s);
    let c2 = Ch { a: Some([1, 2].iter()), b: [3].iter() };
    for x in c2 { print!("{} ", x); } println!();
}
