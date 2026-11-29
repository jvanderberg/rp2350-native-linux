//@ milestone: M6
// G31 (L): a trait impl's associated fn through a type path with modules
// before the type (`m::S::from`, `std::io::Error::from`, `crate::`,
// `super::`, `self::`).
use std::io;
mod m {
    pub struct S(pub u8);
    impl From<u8> for S { fn from(x: u8) -> S { S(x) } }
    pub mod n { pub struct T(pub u16); impl Default for T { fn default() -> T { T(7) } } }
    pub fn g() -> u8 { super::m::S::from(4).0 + self::S::from(1).0 }
}
fn main() {
    let s = m::S::from(3);
    let t = m::n::T::default();
    let u = crate::m::S::from(5);
    let e = std::io::Error::from(std::io::ErrorKind::Other);
    let f = io::Error::from(io::ErrorKind::NotFound);
    let g = std::string::String::from("a");
    println!("{} {} {} {} {:?} {:?} {}", s.0, t.0, u.0, m::g(), e.kind(), f.kind(), g);
}
