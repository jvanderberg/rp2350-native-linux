//@ milestone: M5
// A `#[track_caller]` impl method called statically: `-a`, `a * b` and
// `a.mul(b)` (its name's) in a non-generic body pass their locations.
use std::ops::{Mul, Neg};
#[derive(Clone, Copy)]
struct V(i16);
impl Neg for V {
    type Output = V;
    #[track_caller]
    fn neg(self) -> V {
        V(-self.0)
    }
}
impl Mul for V {
    type Output = V;
    #[track_caller]
    fn mul(self, o: V) -> V {
        V(self.0 * o.0)
    }
}
fn main() {
    let a = -V(3);
    let b = a * V(7);
    println!("{} {}", a.0, b.0);
    let big = V(300);
    let c = big.mul(big);
    println!("{}", c.0);
}
