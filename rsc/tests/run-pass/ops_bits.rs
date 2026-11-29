//@ milestone: M5
// The bit and shift operator traits: a user type overloading `&` `|` `^`
// `<<` and `>>=`, and the compiler-known impls at the primitives through
// generic fns (the bit ones at the ints and bool; a shift by any integer
// type, Output Self; the *Assigns).
use std::ops::{BitAnd, BitAndAssign, BitOr, BitOrAssign, BitXor, BitXorAssign, Shl, ShlAssign, Shr, ShrAssign};
#[derive(Clone, Copy, Debug)]
struct Bits(u8);
impl BitAnd for Bits { type Output = Bits; fn bitand(self, o: Bits) -> Bits { Bits(self.0 & o.0) } }
impl BitOr for Bits { type Output = Bits; fn bitor(self, o: Bits) -> Bits { Bits(self.0 | o.0) } }
impl BitXor for Bits { type Output = Bits; fn bitxor(self, o: Bits) -> Bits { Bits(self.0 ^ o.0) } }
impl Shl<u32> for Bits { type Output = Bits; fn shl(self, n: u32) -> Bits { Bits(self.0 << n) } }
impl ShrAssign<u32> for Bits { fn shr_assign(&mut self, n: u32) { self.0 >>= n; } }
fn bits<T: BitAnd<Output = T> + BitOr<Output = T> + BitXor<Output = T> + Copy>(a: T, b: T) -> (T, T, T) {
    (a & b, a | b, a ^ b)
}
fn shifts<T: Shl<i32, Output = T> + Shr<u8, Output = T> + Copy>(a: T) -> (T, T) {
    (a << 3, a >> 1u8)
}
fn assign<T: BitAndAssign + BitOrAssign + BitXorAssign + ShlAssign<u32> + ShrAssign<u32> + Copy>(a: T, b: T) -> T {
    let mut x = a;
    x |= b;
    x <<= 2;
    x ^= a;
    x >>= 1;
    x &= b;
    x
}
fn main() {
    let (p, q) = (Bits(0b1100), Bits(0b1010));
    let mut r = (p & q) | (p ^ q) << 1;
    r >>= 2;
    println!("{:?} {:?} {:?}", p & q, p ^ q, r);
    println!("{:?} {:?} {:?}", bits(12u8, 10), bits(-6i32, 3), bits(true, false));
    println!("{:?} {:?}", shifts(5i64), shifts(-16i16));
    println!("{} {} {}", assign(5u32, 3), assign(-9i64, 6), assign(0x0fu16, 0xf0));
}
