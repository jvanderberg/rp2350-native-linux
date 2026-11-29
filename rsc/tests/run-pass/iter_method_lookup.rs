//@ milestone: M6
// Method lookup through impls (local Iterator-like stubs): a blanket
// impl's method on a type parameter (`j.into_it()`, J: It), and an impl
// for `&mut I` whose bound fails is passed over for the inherent or
// builtin method one deref on (`x.len()` at `&mut [T]`, `&mut String`;
// `f.write_str` in a Debug impl beside `impl Hasher for &mut H`); an
// associated fn without `self` is no method (`W::clone`, then String's).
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
trait Hasher { fn write_str(&mut self, s: &str); fn finish(&self) -> u64; }
impl<H: Hasher + ?Sized> Hasher for &mut H { fn write_str(&mut self, s: &str) { (**self).write_str(s) } fn finish(&self) -> u64 { (**self).finish() } }
struct Sum(u64);
impl Hasher for Sum { fn write_str(&mut self, s: &str) { self.0 += s.len() as u64; } fn finish(&self) -> u64 { self.0 } }
struct P;
impl std::fmt::Debug for P { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.write_str("P!") } }
struct Wr<T>(T);
impl<T> Wr<T> { #[allow(dead_code)] fn clone(orig: &Wr<T>) -> Wr<T> { loop { let _ = orig; } } }
impl<T> std::ops::Deref for Wr<T> { type Target = T; fn deref(&self) -> &T { &self.0 } }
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
    let mut h = Sum(0);
    (&mut h).write_str("abc");
    println!("{:?} {}", P, h.finish());
    let w = Wr(String::from("wr"));
    let s: String = w.clone();
    println!("{}", s);
}
