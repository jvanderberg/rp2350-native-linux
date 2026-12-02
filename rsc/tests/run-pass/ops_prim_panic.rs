//@ milestone: M5
// The compiler-known operator impls panic at their caller (core's are
// `#[track_caller]`): `x.add(y)`, `<i32 as Mul>::mul(..)` and `-x` at a
// primitive call them directly; a generic `a + b` at i32 overflows at
// that `a + b`, with the crate's overflow checks.
use std::ops::{Add, Mul, Neg, SubAssign};
fn sum<T: Add<Output = T>>(a: T, b: T) -> T {
    a + b
}
fn twice<T: SubAssign + Copy>(x: &mut T, d: T) {
    *x -= d;
    *x -= d;
}
fn main() {
    let x = 40i32;
    let y = x.add(2);
    let z = <i32 as Mul>::mul(y, 3);
    let n = 7i8.neg();
    let mut m = 10u8;
    twice(&mut m, 3);
    println!("{} {} {} {}", y, z, n, m);
    println!("{}", sum(i32::MAX - 1, 1));
    println!("{}", sum(i32::MAX, 1));
}
