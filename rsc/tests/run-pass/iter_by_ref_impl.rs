//@ milestone: M6
// An `impl<I: It> It for &mut I` (std's by_ref impl, a local stub) is no
// method candidate for `&mut Acc` when `Acc: It` doesn't hold: `acc.last()`
// is Acc's inherent `last`, one deref on (stress_1k's pattern). With `I: It`
// it is: `f(&mut it)` and `(&mut it).last()` go through it.
trait It {
    type Item;
    fn next(&mut self) -> Option<Self::Item>;
    fn last(mut self) -> Option<Self::Item> where Self: Sized {
        let mut l = None;
        while let Some(x) = self.next() { l = Some(x); }
        l
    }
}
impl<I: It> It for &mut I {
    type Item = I::Item;
    fn next(&mut self) -> Option<I::Item> { (**self).next() }
}
struct Acc { v: Vec<u32> }
impl Acc {
    fn last(&self) -> u32 { self.v[self.v.len() - 1] }
    fn push(&mut self, x: u32) { self.v.push(x); }
}
fn work(acc: &mut Acc) -> u32 { acc.push(7); acc.last() }
struct Down(u32);
impl It for Down {
    type Item = u32;
    fn next(&mut self) -> Option<u32> { if self.0 == 0 { None } else { self.0 -= 1; Some(self.0) } }
}
fn first<I: It>(mut i: I) -> Option<I::Item> { i.next() }
fn main() {
    let mut acc = Acc { v: Vec::new() };
    println!("{}", work(&mut acc));
    let mut d = Down(5);
    println!("{:?}", first(&mut d));
    println!("{:?} {:?}", (&mut d).last(), d.next());
}
