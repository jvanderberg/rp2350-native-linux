//@ milestone: M6
// An associated type with bounds (a local Iterator/IntoIterator stub):
// `type IntoIter: It<Item = Self::Item>` and a plain `type I: It`, used
// through a generic bound, then through impls.
trait It {
    type Item;
    fn next(&mut self) -> Option<Self::Item>;
}
trait IntoIt {
    type Item;
    type IntoIter: It<Item = Self::Item>;
    fn into_it(self) -> Self::IntoIter;
}
trait Src {
    type I: It;
    fn src(&self) -> Self::I;
}
struct Count(u32, u32);
impl It for Count {
    type Item = u32;
    fn next(&mut self) -> Option<u32> {
        if self.0 < self.1 { self.0 += 1; Some(self.0) } else { None }
    }
}
struct Upto(u32);
impl IntoIt for Upto {
    type Item = u32;
    type IntoIter = Count;
    fn into_it(self) -> Count { Count(0, self.0) }
}
impl Src for Upto {
    type I = Count;
    fn src(&self) -> Count { Count(10, 10 + self.0) }
}
fn sum<T: IntoIt<Item = u32>>(t: T) -> u32 {
    let mut it = t.into_it();
    let mut s = 0;
    while let Some(x) = it.next() { s += x; }
    s
}
fn first<T: IntoIt>(t: T) -> Option<T::Item> { t.into_it().next() }
fn count<S: Src>(s: &S) -> u32 {
    let mut i = s.src();
    let mut n = 0;
    while let Some(_) = i.next() { n += 1; }
    n
}
fn main() {
    println!("{}", sum(Upto(4)));
    println!("{:?}", first(Upto(3)));
    println!("{}", count(&Upto(5)));
}
