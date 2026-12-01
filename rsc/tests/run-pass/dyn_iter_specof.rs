//@ milestone: M6
// G132 (P's mirror): a std-shaped trait with Sized-only methods, a
// SpecOf subtrait with a blanket impl and one for its dyn, and ?Sized impls
// for &mut I and Box<I>: the dyn paths take the dyn impl (after S's G208).
// A mirror of std-lite's Iterator and the G132 draft: SpecOf picks the
// sized iterator's spec bits and try_fold, or a dyn's defaults.
trait It {
    type Item;
    fn next(&mut self) -> Option<Self::Item>;
    fn size_hint(&self) -> (usize, Option<usize>) { (0, None) }
    fn spec() -> u8 where Self: Sized { 0 }
    fn try_fold<B, F: FnMut(B, Self::Item) -> Result<B, B>>(&mut self, init: B, f: F) -> Result<B, B> where Self: Sized {
        let mut f = f;
        let mut acc = init;
        while let Some(x) = self.next() { acc = f(acc, x)?; }
        Ok(acc)
    }
    fn map<U, F: FnMut(Self::Item) -> U>(self, f: F) -> Map<Self, F> where Self: Sized { Map { i: self, f } }
    fn total(mut self) -> u32 where Self: Sized, Self: It<Item = u32> {
        match self.try_fold(0, |a, x| Ok(a + x)) { Ok(t) | Err(t) => t }
    }
}
trait SpecOf: It {
    fn spec_of() -> u8;
    fn try_fold_of<B, F: FnMut(B, Self::Item) -> Result<B, B>>(&mut self, init: B, f: F) -> Result<B, B>;
}
impl<I: It> SpecOf for I {
    fn spec_of() -> u8 { I::spec() }
    fn try_fold_of<B, F: FnMut(B, I::Item) -> Result<B, B>>(&mut self, init: B, f: F) -> Result<B, B> { self.try_fold(init, f) }
}
impl<T> SpecOf for dyn It<Item = T> {
    fn spec_of() -> u8 { 0 }
    fn try_fold_of<B, F: FnMut(B, T) -> Result<B, B>>(&mut self, init: B, f: F) -> Result<B, B> {
        let mut f = f;
        let mut acc = init;
        while let Some(x) = self.next() { acc = f(acc, x)?; }
        Ok(acc)
    }
}
impl<I: SpecOf + ?Sized> It for &mut I {
    type Item = I::Item;
    fn next(&mut self) -> Option<Self::Item> { (**self).next() }
    fn size_hint(&self) -> (usize, Option<usize>) { (**self).size_hint() }
    fn spec() -> u8 { I::spec_of() & 1 }
    fn try_fold<B, F: FnMut(B, Self::Item) -> Result<B, B>>(&mut self, init: B, f: F) -> Result<B, B> { (**self).try_fold_of(init, f) }
}
impl<I: SpecOf + ?Sized> It for Box<I> {
    type Item = I::Item;
    fn next(&mut self) -> Option<Self::Item> { (**self).next() }
    fn size_hint(&self) -> (usize, Option<usize>) { (**self).size_hint() }
    fn spec() -> u8 { I::spec_of() & 1 }
    fn try_fold<B, F: FnMut(B, Self::Item) -> Result<B, B>>(&mut self, init: B, f: F) -> Result<B, B> { (**self).try_fold_of(init, f) }
}
struct Map<I, F> { i: I, f: F }
impl<U, I: It, F: FnMut(I::Item) -> U> It for Map<I, F> {
    type Item = U;
    fn next(&mut self) -> Option<U> { self.i.next().map(&mut self.f) }
}
struct C(u32, u32);
impl It for C {
    type Item = u32;
    fn next(&mut self) -> Option<u32> { if self.0 < self.1 { self.0 += 1; Some(self.0 - 1) } else { None } }
    fn size_hint(&self) -> (usize, Option<usize>) { let n = (self.1 - self.0) as usize; (n, Some(n)) }
    fn spec() -> u8 { 7 }
}
fn spec_of<I: It>(_: &I) -> u8 { I::spec() }
fn main() {
    let mut b: Box<dyn It<Item = u32>> = Box::new(C(0, 4));
    let r: &mut dyn It<Item = u32> = &mut *b;
    println!("{} {}", spec_of(&r), r.map(|x| x * 2).total());
    println!("{:?}", b.next());
    let b2: Box<dyn It<Item = u32>> = Box::new(C(10, 13));
    println!("{} {:?}", spec_of(&b2), b2.size_hint());
    println!("{}", b2.map(|x| x + 1).total());
    let mut c = C(0, 5);
    let rc = &mut c;
    println!("{} {}", spec_of(&rc), rc.total());
    println!("{:?}", c.next());
    let bc: Box<C> = Box::new(C(1, 3));
    println!("{} {}", spec_of(&bc), bc.total());
}
