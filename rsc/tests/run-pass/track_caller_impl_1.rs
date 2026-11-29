//@ milestone: M5
// A `#[track_caller]` impl method reached from a `#[track_caller]` generic
// fn's `a - b`: the generic fn's caller's location.
use std::ops::Sub;
#[derive(Clone, Copy)]
struct V(u8);
impl Sub for V {
    type Output = V;
    #[track_caller]
    fn sub(self, o: V) -> V {
        if o.0 > self.0 {
            panic!("{} - {}", self.0, o.0);
        }
        V(self.0 - o.0)
    }
}
#[track_caller]
fn diff<T: Sub<Output = T>>(a: T, b: T) -> T {
    a - b
}
fn main() {
    println!("{}", diff(V(5), V(3)).0);
    let x = V(1);
    println!("{}", diff(x, V(2)).0);
}
