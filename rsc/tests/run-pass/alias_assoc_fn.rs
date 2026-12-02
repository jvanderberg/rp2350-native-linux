//@ milestone: M6
// G256: `Alias::assoc_fn(..)` of a generic type alias keeps the alias's
// arguments (`type WU8 = W<u8>; WU8::new(3)` is a W<u8>, the literal a u8)
use std::cell::UnsafeCell;
trait K: Copy { fn kind() -> u32; fn from(b: u32) -> Self; }
impl K for u8 { fn kind() -> u32 { 1 } fn from(b: u32) -> u8 { b as u8 } }
impl K for i8 { fn kind() -> u32 { 3 } fn from(b: u32) -> i8 { b as i8 } }
impl K for u32 { fn kind() -> u32 { 0 } fn from(b: u32) -> u32 { b } }
impl K for isize { fn kind() -> u32 { 2 } fn from(b: u32) -> isize { b as isize } }
struct W<T: K> { v: UnsafeCell<T> }
unsafe impl<T: K> Sync for W<T> {}
type WU8 = W<u8>;
type WOf<T> = W<T>;
mod m { pub type WI8 = super::W<i8>; }
impl<T: K> W<T> {
    const fn new(v: T) -> W<T> { W { v: UnsafeCell::new(v) } }
    fn k(&self) -> u32 { T::kind() }
    fn f(&self) -> T { T::from(260) }
    fn get(&self) -> T { unsafe { *self.v.get() } }
}
fn main() {
    let a = WU8::new(3);
    let b: W<u8> = W::new(3);
    let c = W::new(3u8);
    println!("{} {} {}", a.k(), b.k(), c.k());
    println!("{} {} {}", a.f(), b.f(), c.f());
    let d = WOf::<isize>::new(-4);
    let e = m::WI8::new(-5);
    println!("{} {} {} {}", d.k(), d.get(), e.k(), e.f());
    static S: WU8 = WU8::new(250);
    println!("{} {}", S.k(), S.f());
}
