//@ milestone: M6
// Method lookup through impls (local Iterator-like stubs): a blanket
// impl's method on a type parameter (`j.into_it()`, J: It), and an impl
// for `&mut I` whose bound fails is passed over for the inherent or
// builtin method one deref on (`x.len()` at `&mut [T]`, `&mut String`).
trait It { type Item; fn next(&mut self) -> Option<Self::Item>; }
trait IntoIt { type Item; type IntoIter: It<Item = Self::Item>; fn into_it(self) -> Self::IntoIter; }
impl<I: It> IntoIt for I { type Item = I::Item; type IntoIter = I; fn into_it(self) -> I { self } }
struct W(u32);
impl It for W { type Item = u32; fn next(&mut self) -> Option<u32> { self.0 += 1; Some(self.0) } }
fn h<J: It>(j: J) -> Option<J::Item> { j.into_it().next() }
fn p<J: It>(j: J) -> Option<J::Item> { let mut i = IntoIt::into_it(j); i.next() }

trait Esi { fn len(&self) -> usize; fn is_empty(&self) -> bool { self.len() == 0 } }
impl<I: Esi + ?Sized> Esi for &mut I { fn len(&self) -> usize { (**self).len() } }
struct M(usize);
impl M { fn is_empty(&self) -> bool { self.0 == 0 } fn chk(&mut self) -> bool { self.is_empty() } }
struct C(usize);
impl Esi for C { fn len(&self) -> usize { self.0 } }
fn a<T>(x: &mut [T]) -> usize { x.len() }
fn b(s: &mut String) -> usize { s.len() }
fn main() {
    println!("{:?} {:?}", h(W(1)), p(W(5)));
    println!("{:?}", W(8).into_it().next());
    println!("{} {}", a(&mut [1, 2, 3]), b(&mut String::from("four")));
    println!("{} {}", M(0).chk(), M(2).chk());
    let mut c = C(3);
    let r = &mut c;
    println!("{} {}", (&r).len(), Esi::is_empty(&r));
}
