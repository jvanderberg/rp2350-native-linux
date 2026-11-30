//@ milestone: M6
// G86: an operator in a generic body on a type whose impl is bounded by
// `T: Copy` (an ICE: the builder's projection of Output ignored the
// body's Copy bounds). The real-world shape: `&Matrix<T>` with T: Num.
use std::ops::{Add, Index, Mul, Sub};
struct W<T>(T);
impl<T: Copy + Mul<Output = T>> Mul for W<T> {
    type Output = T;
    fn mul(self, o: W<T>) -> T { self.0 * o.0 }
}
impl<T: Copy + Add<Output = T>> Add for W<T> {
    type Output = W<T>;
    fn add(self, o: W<T>) -> W<T> { W(self.0 + o.0) }
}
fn f<T: Copy + Mul<Output = T>>(a: T, b: T) -> T { W(a) * W(b) }
fn g<T: Copy + Add<Output = T>>(a: T, b: T) -> T { (W(a) + W(b) + W(a)).0 }

trait Num: Copy + Add<Output = Self> + Sub<Output = Self> + Mul<Output = Self> {
    fn zero() -> Self;
}
impl Num for i64 { fn zero() -> i64 { 0 } }
impl Num for f64 { fn zero() -> f64 { 0.0 } }

struct Matrix<T> { n: usize, v: Vec<T> }
impl<T: Copy> Index<(usize, usize)> for Matrix<T> {
    type Output = T;
    fn index(&self, ij: (usize, usize)) -> &T { &self.v[ij.0 * self.n + ij.1] }
}
impl<'a, T: Num> Mul for &'a Matrix<T> {
    type Output = Matrix<T>;
    fn mul(self, o: &'a Matrix<T>) -> Matrix<T> {
        let n = self.n;
        let mut v = Vec::new();
        for i in 0..n {
            for j in 0..n {
                let mut s = T::zero();
                for k in 0..n { s = s + self[(i, k)] * o[(k, j)]; }
                v.push(s);
            }
        }
        Matrix { n, v }
    }
}
impl<'a, T: Num> Sub for &'a Matrix<T> {
    type Output = Matrix<T>;
    fn sub(self, o: &'a Matrix<T>) -> Matrix<T> {
        Matrix { n: self.n, v: self.v.iter().zip(o.v.iter()).map(|(&a, &b)| a - b).collect() }
    }
}
impl<T: Num> Matrix<T> {
    fn square(&self) -> Matrix<T> { self * self }
    fn commutator(&self, o: &Matrix<T>) -> Matrix<T> { &(self * o) - &(o * self) }
    fn trace(&self) -> T {
        let mut s = T::zero();
        for i in 0..self.n { s = s + self[(i, i)]; }
        s
    }
}
fn main() {
    println!("{} {}", f(2i64, 3), g(1u8, 2));
    println!("{}", f(1.5f64, 4.0));
    let a = Matrix { n: 2, v: vec![1i64, 2, 3, 4] };
    let b = Matrix { n: 2, v: vec![0i64, 1, 1, 0] };
    let sq = a.square();
    println!("{:?} {}", sq.v, sq.trace());
    println!("{:?}", a.commutator(&b).v);
    let c = Matrix { n: 2, v: vec![0.5f64, 0.0, 0.0, 2.0] };
    println!("{:?}", c.square().v);
}
