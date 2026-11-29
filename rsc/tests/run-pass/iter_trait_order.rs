//@ milestone: M6
// A trait's supertraits named before their own headers (an `Rhs = Self`
// default, an associated type), and a Copy supertrait: `T: Step` copies.
pub trait Step: Copy + Le + Src {}
pub trait Le<Rhs = Self> { fn le_(&self, o: &Rhs) -> bool; }
pub trait Src { type Item; fn get(&self) -> Self::Item; }
impl Le for u32 { fn le_(&self, o: &u32) -> bool { *self <= *o } }
impl Src for u32 { type Item = u8; fn get(&self) -> u8 { *self as u8 } }
impl Step for u32 {}
fn lt<T: Step>(a: T, b: T) -> bool { a.le_(&b) }
fn cp<T: Step>(a: T) -> (T, T) { let b = a; (a, b) }
fn get<T: Step>(a: T) -> T::Item { a.get() }
struct R<A> { lo: A, hi: A }
impl<A: Step> R<A> {
    fn both(&self) -> (A, A) { (self.lo, self.hi) }
}
fn main() {
    println!("{} {}", lt(1u32, 2), lt(3u32, 2));
    println!("{:?} {}", cp(3u32), get(300u32));
    println!("{:?}", R { lo: 1u32, hi: 9 }.both());
}
