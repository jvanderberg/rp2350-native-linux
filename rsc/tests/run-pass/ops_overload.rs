//@ milestone: M5
// Operator overloading: `a + b` on an ADT or a type parameter is
// `Add::add(a, b)` (and -, *, /, %), `-a` and `!a` are Neg and Not, `a += b`
// is `AddAssign::add_assign(&mut a, b)`; impls for references, an Rhs other
// than Self, a non-Copy operand moved, generic bounds (at ADTs: std has no
// impls for the primitive types yet). Scalars unchanged.
use std::ops::{Add, AddAssign, Div, DivAssign, Mul, MulAssign, Neg, Not, Rem, RemAssign, Sub, SubAssign};

#[derive(Clone, Copy, Debug, PartialEq)]
struct V(i32, i32);
impl Add for V { type Output = V; fn add(self, o: V) -> V { V(self.0 + o.0, self.1 + o.1) } }
impl Sub for V { type Output = V; fn sub(self, o: V) -> V { V(self.0 - o.0, self.1 - o.1) } }
impl Mul<i32> for V { type Output = V; fn mul(self, k: i32) -> V { V(self.0 * k, self.1 * k) } }
impl Div<i32> for V { type Output = V; fn div(self, k: i32) -> V { V(self.0 / k, self.1 / k) } }
impl Rem<i32> for V { type Output = V; fn rem(self, k: i32) -> V { V(self.0 % k, self.1 % k) } }
impl Neg for V { type Output = V; fn neg(self) -> V { V(-self.0, -self.1) } }
impl Not for V { type Output = bool; fn not(self) -> bool { self.0 == 0 && self.1 == 0 } }
impl AddAssign for V { fn add_assign(&mut self, o: V) { self.0 += o.0; self.1 += o.1; } }
impl SubAssign for V { fn sub_assign(&mut self, o: V) { self.0 -= o.0; self.1 -= o.1; } }
impl MulAssign<i32> for V { fn mul_assign(&mut self, k: i32) { self.0 *= k; self.1 *= k; } }
impl DivAssign<i32> for V { fn div_assign(&mut self, k: i32) { self.0 /= k; self.1 /= k; } }
impl RemAssign<i32> for V { fn rem_assign(&mut self, k: i32) { self.0 %= k; self.1 %= k; } }
impl<'a> Add<&'a V> for &'a V { type Output = V; fn add(self, o: &V) -> V { V(self.0 + o.0 + 100, self.1 + o.1) } }

// a non-Copy operand: `+` moves it
#[derive(Debug)]
struct Words(Vec<u8>);
impl Add for Words {
    type Output = Words;
    fn add(mut self, o: Words) -> Words { let mut i = 0; while i < o.0.len() { self.0.push(o.0[i]); i += 1; } self }
}

fn sum<T: Add<Output = T> + Copy>(a: T, b: T, c: T) -> T { a + b + c }
fn bump<T: AddAssign + Copy>(x: &mut T, d: T) { *x += d; *x += d; }
fn neg_all<T: Neg<Output = T>>(x: T) -> T { -x }

struct Holder { v: V, n: i32 }

fn main() {
    let a = V(1, 2);
    let b = V(10, 20);
    println!("{:?} {:?} {:?} {:?} {:?}", a + b, b - a, a * 3, b / 4, b % 7);
    println!("{:?} {} {}", -a, !a, !V(0, 0));
    println!("{:?}", &a + &b);
    let mut c = a;
    c += b;
    c -= V(1, 1);
    c *= 2;
    c /= 3;
    c %= 5;
    println!("{:?}", c);
    let mut h = Holder { v: a, n: 4 };
    h.v += V(5, 5);
    h.n += 1;
    println!("{:?} {}", h.v, h.n);
    let w = Words(vec![1, 2]) + Words(vec![3]);
    println!("{:?}", w);
    println!("{:?}", sum(a, b, V(0, 1)));
    let mut x = V(0, 0);
    bump(&mut x, V(2, 3));
    println!("{:?} {:?}", x, neg_all(a));
    let mut vs = [V(1, 1), V(2, 2)];
    vs[1] += vs[0];
    println!("{:?} {}", vs, 3 * 4 + 1 - -2);
}
