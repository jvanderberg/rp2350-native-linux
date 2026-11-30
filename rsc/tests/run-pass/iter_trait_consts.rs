//@ milestone: M6
// G82: associated consts in traits: required and defaulted, read as
// `Ty::N`, `<Ty as Tr>::N`, `Self::N` in a default method, and `T::N`
// through a bound in generic code (mono picks the impl's).
trait Shape {
    const SIDES: u32;
    const NAME: &'static str = "shape";
    const DOUBLE: u32 = Self::SIDES * 2;
    fn sides(&self) -> u32 { Self::SIDES }
    fn name(&self) -> &'static str { Self::NAME }
}
struct Tri;
struct Sq;
struct Poly<T>(T);
impl Shape for Tri { const SIDES: u32 = 3; }
impl Shape for Sq { const SIDES: u32 = 4; const NAME: &'static str = "square"; }
impl<T> Shape for Poly<T> { const SIDES: u32 = 7; }
fn total<T: Shape>(_x: &T) -> u32 { T::SIDES * 10 + T::DOUBLE }
fn label<S: Shape>(s: &S) -> String { format!("{}:{}", S::NAME, s.sides()) }
trait Unit { const ZERO: Self; const ONE: Self; }
impl Unit for i64 { const ZERO: i64 = 0; const ONE: i64 = 1; }
impl Unit for u8 { const ZERO: u8 = 0; const ONE: u8 = 1; }
fn count<U: Unit + Copy + std::ops::Add<Output = U>>(n: usize) -> U {
    let mut x = U::ZERO;
    for _ in 0..n { x = x + U::ONE; }
    x
}
struct Buf;
impl Buf { const CAP: usize = 8; }
fn main() {
    println!("{} {}", Tri::SIDES, <Sq as Shape>::SIDES);
    println!("{} {} {}", Tri::NAME, Sq::NAME, Tri::DOUBLE);
    println!("{} {} {}", Tri.sides(), total(&Sq), total(&Poly(1u8)));
    println!("{} {} {}", label(&Tri), label(&Sq), Sq.name());
    let a = [0u8; Buf::CAP];
    let b = [1u16; Tri::SIDES as usize];
    println!("{} {}", a.len(), b.len());
    println!("{} {}", count::<i64>(5), count::<u8>(3));
    println!("{}", <Poly<i32> as Shape>::NAME);
}
