//@ milestone: M6
// G105: inherent impls of one ADT whose self types can't be equal
// (`W<&'a T>` and `W<&'a mut T>`, `W<u8>` and `W<u16>`) may share a method
// name; a call picks the impl its receiver's type fits.
struct W<T>(T);
impl<'a, T> W<&'a T> { fn get(&self) -> &T { self.0 } }
impl<'a, T> W<&'a mut T> { fn get(&mut self) -> &mut T { &mut *self.0 } }
impl W<u8> { fn kind(&self) -> &'static str { "u8" } const BITS: u32 = 8; }
impl W<u16> { fn kind(&self) -> &'static str { "u16" } }
impl<T> W<(T, u8)> { fn tag(&self) -> u8 { (self.0).1 } }
impl<T> W<(T, char)> { fn tag(&self) -> u8 { (self.0).1 as u8 } }
fn shared<T: std::fmt::Debug>(w: &W<&T>) -> String { format!("{:?}", w.get()) }
fn main() {
    let x = 5;
    let a = W(&x);
    let mut y = 6;
    let mut b = W(&mut y);
    *b.get() += 1;
    println!("{} {} {}", a.get(), b.get(), shared(&W(&"s")));
    println!("{} {} {}", W(1u8).kind(), W(2u16).kind(), W::<u8>::BITS);
    println!("{} {}", W(("a", 3u8)).tag(), W((1.5f64, 'A')).tag());
}
