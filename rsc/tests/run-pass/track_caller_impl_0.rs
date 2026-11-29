//@ milestone: M5
// `#[track_caller]` on an impl's method alone (as core's operator impls
// are): a generic body's `a + b`, resolved to it at the instance, passes
// that `a + b`'s location; the impl's own overflow check panics there.
use std::ops::Add;
#[derive(Clone, Copy)]
struct V(i32);
impl Add for V {
    type Output = V;
    #[track_caller]
    fn add(self, o: V) -> V {
        V(self.0 + o.0)
    }
}
fn g<T: Add<Output = T>>(a: T, b: T) -> T {
    a + b
}
fn main() {
    let a = V(1) + V(2);
    let b = g(a, V(4));
    println!("{} {}", a.0, b.0);
    let c = g(V(i32::MAX), V(1));
    println!("{}", c.0);
}
