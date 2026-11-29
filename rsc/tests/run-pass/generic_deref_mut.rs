//@ milestone: M5
// H's reports: a generic DerefMut/IndexMut impl naming the inherited
// associated type concretely (`-> &mut T` for `Self::Target`), and a
// generic Deref whose Target is built from the impl's parameter (`[T]`,
// Vec's shape) under DerefMut's supertrait check.
use std::ops::{Deref, DerefMut, Index, IndexMut};
struct W<T> {
    x: T,
}
impl<T> Deref for W<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.x
    }
}
impl<T> DerefMut for W<T> {
    fn deref_mut(&mut self) -> &mut T {
        &mut self.x
    }
}
struct V<T> {
    x: [T; 2],
}
impl<T> Index<usize> for V<T> {
    type Output = T;
    fn index(&self, i: usize) -> &T {
        &self.x[i]
    }
}
impl<T> IndexMut<usize> for V<T> {
    fn index_mut(&mut self, i: usize) -> &mut T {
        &mut self.x[i]
    }
}
struct S<T> {
    x: [T; 2],
}
impl<T> Deref for S<T> {
    type Target = [T];
    fn deref(&self) -> &[T] {
        &self.x
    }
}
impl<T> DerefMut for S<T> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.x
    }
}
fn main() {
    let mut w = W { x: 3u32 };
    *w += 1;
    let mut v = V { x: [1u8, 2] };
    v[1] = 5;
    let mut s = S { x: [1u8, 2] };
    s[0] = 7;
    println!("{} {} {} {}", *w, v[1], s[0], s.len());
}
