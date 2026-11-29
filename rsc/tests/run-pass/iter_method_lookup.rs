//@ milestone: M6
// Method lookup through impls (local Iterator-like stubs): a blanket
// impl's method on a type parameter (`j.into_it()`, J: It).
trait It { type Item; fn next(&mut self) -> Option<Self::Item>; }
trait IntoIt { type Item; type IntoIter: It<Item = Self::Item>; fn into_it(self) -> Self::IntoIter; }
impl<I: It> IntoIt for I { type Item = I::Item; type IntoIter = I; fn into_it(self) -> I { self } }
struct W(u32);
impl It for W { type Item = u32; fn next(&mut self) -> Option<u32> { self.0 += 1; Some(self.0) } }
fn h<J: It>(j: J) -> Option<J::Item> { j.into_it().next() }
fn p<J: It>(j: J) -> Option<J::Item> { let mut i = IntoIt::into_it(j); i.next() }
fn main() {
    println!("{:?} {:?}", h(W(1)), p(W(5)));
    println!("{:?}", W(8).into_it().next());
}
