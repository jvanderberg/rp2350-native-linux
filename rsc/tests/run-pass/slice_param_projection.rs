//@ milestone: M6
// G219: `<[T] as TO>::Owned` with T a signature's parameter is the
// `[T]` impl's `Vec<T>` (its `T: Clone` holds where it's used), not `()`;
// the blanket `impl<T: Clone> TO for T` is implicitly Sized, so it isn't a
// candidate at `[T]` or `str`.
use std::borrow::Borrow;
trait TO {
    type Owned: Borrow<Self>;
    fn t_o(&self) -> Self::Owned;
}
impl<T: Clone> TO for T {
    type Owned = T;
    fn t_o(&self) -> T { self.clone() }
}
impl<T: Clone> TO for [T] {
    type Owned = Vec<T>;
    fn t_o(&self) -> Vec<T> { self.to_vec() }
}
impl TO for str {
    type Owned = String;
    fn t_o(&self) -> String { String::from(self) }
}
enum C<'a, B: ?Sized + TO + 'a> { Bo(&'a B), Ow(<B as TO>::Owned) }
fn own<'a, T: Clone>(v: Vec<T>) -> C<'a, [T]> { C::Ow(v) }
fn back<'a, T: Clone>(s: &'a [T]) -> C<'a, [T]> { C::Bo(s) }
fn owned<T: Clone>(s: &[T]) -> Vec<T> { s.t_o() }
fn main() {
    let c = own(vec![1u8, 2]);
    match c { C::Ow(v) => println!("{:?}", v), C::Bo(_) => {} }
    let a = [3u16, 4, 5];
    match back(&a) { C::Bo(s) => println!("{:?}", s), C::Ow(_) => {} }
    println!("{:?} {} {}", owned(&a[1..]), "hi".t_o(), 7u8.t_o());
    let s: C<str> = C::Ow(String::from("own"));
    if let C::Ow(x) = s { println!("{}", x); }
}
