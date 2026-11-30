//@ milestone: M6
// G90: method lookup autorefs to a trait impl on `&T` (and `&mut T`) for
// a by-value `self`, as rustc's probe steps do: `a.mul(&a)` with
// `impl Mul for &M`.
use std::ops::{Add, Mul};
#[derive(Debug)]
struct M(i64);
impl<'a> Mul for &'a M { type Output = M; fn mul(self, o: &'a M) -> M { M(self.0 * o.0) } }
impl<'a> Add<i64> for &'a M { type Output = i64; fn add(self, o: i64) -> i64 { self.0 + o } }
trait Bump { fn bump(self) -> i64; }
impl<'a> Bump for &'a mut M { fn bump(self) -> i64 { self.0 += 1; self.0 } }
fn main() {
    let a = M(3);
    println!("{:?}", a.mul(&a));
    println!("{:?} {:?}", &a * &a, Mul::mul(&a, &a));
    println!("{}", a.add(4));
    let mut b = M(10);
    println!("{} {}", b.bump(), b.bump());
    let r = &a;
    println!("{:?}", r.mul(r));
}
