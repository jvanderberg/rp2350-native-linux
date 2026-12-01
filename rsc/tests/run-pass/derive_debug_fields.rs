//@ milestone: M6
// G184: a derived Debug's fields at this crate's types: an impl written
// after the derive, through a tuple, a reference, an array and a Box, a
// generic, a module's, a recursive enum; std's raw pointer and Chars
// fields aren't rejected (not formatted here: their text is rustc's own)
use std::fmt;
#[derive(Debug)]
struct C<T> { a: Later, b: (u8, &'static Later), g: Gen<T>, e: E }
mod m { #[derive(Debug)] pub struct Inner(pub u8); }
#[derive(Debug)]
struct D(m::Inner, [Later; 2], Box<Later>);
#[derive(Debug)]
#[allow(dead_code)]
struct P<'a> { p: *const u8, c: std::str::Chars<'a> }
struct Later;
impl fmt::Debug for Later { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { write!(f, "L") } }
#[derive(Debug)]
struct Gen<T>(T);
#[derive(Debug)]
enum E { A(Box<E>), B }
static LL: Later = Later;
fn main() {
    let q = P { p: core::ptr::null(), c: "ab".chars() };
    println!("{}", q.c.count() + q.p.is_null() as usize);
    println!("{:?} {:?}", C { a: Later, b: (1, &LL), g: Gen(2u8), e: E::A(Box::new(E::B)) }, D(m::Inner(3), [Later, Later], Box::new(Later))); }
