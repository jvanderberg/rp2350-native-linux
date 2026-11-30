//@ milestone: M6
// G101: method lookup drops a candidate whose impl bound fails at a
// parameter only that bound fixes: `[String]` has no `B` (String isn't
// `Bor<[_]>`), `[Vec<u8>]` no `A`; so neither `f` is ambiguous.
trait Bor<B: ?Sized> { fn bor(&self) -> &B; }
impl Bor<str> for String { fn bor(&self) -> &str { self } }
impl<T> Bor<[T]> for Vec<T> { fn bor(&self) -> &[T] { self } }
trait A { fn f(&self) -> usize; }
trait B<T> { fn f(&self) -> Vec<T>; }
impl<S: Bor<str>> A for [S] { fn f(&self) -> usize { self.len() } }
impl<T: Copy, V: Bor<[T]>> B<T> for [V] { fn f(&self) -> Vec<T> { self[0].bor().to_vec() } }
fn main() { let a = vec![String::from("x")]; let b = vec![vec![7u8, 8]];
    println!("{} {:?}", a[..].f(), b[..].f()); }
