//@ milestone: M6
// G119: a trait path's own arguments in a call (`Get::<u8>::get(&w)`)
// choose between impls that differ only in them.
trait Get<T: ?Sized> { fn get(&self) -> &T; }
struct W(u8, [u8; 2]);
impl Get<u8> for W { fn get(&self) -> &u8 { &self.0 } }
impl Get<[u8]> for W { fn get(&self) -> &[u8] { &self.1 } }
trait Conv<T> { fn conv(self) -> T; }
impl Conv<u32> for u8 { fn conv(self) -> u32 { self as u32 + 100 } }
impl Conv<char> for u8 { fn conv(self) -> char { self as char } }
fn main() {
    let w = W(1, [2, 3]);
    println!("{} {}", Get::<u8>::get(&w), Get::<[u8]>::get(&w).len());
    println!("{} {}", Conv::<u32>::conv(7u8), Conv::<char>::conv(b'q'));
    println!("{}", <W as Get<[u8]>>::get(&w)[1]);
}
