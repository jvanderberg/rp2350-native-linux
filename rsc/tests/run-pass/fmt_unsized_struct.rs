//@ milestone: M6
// G238: {:?} and {} of a &UnsizedStruct (G234) keep the tail's length: a user
// fmt gets the fat reference, a derived Debug runs at the place
use std::fmt;
struct Bytes { inner: [u8] }
impl fmt::Debug for Bytes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Bytes(len {})", self.inner.len())
    }
}
impl fmt::Display for Bytes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.inner.len())
    }
}
fn bytes(b: &[u8]) -> &Bytes { unsafe { &*(b as *const [u8] as *const Bytes) } }
fn main() {
    let b = bytes(b"hello");
    println!("{}", b.inner.len());
    println!("{:?}", b);
    println!("{}", b);
    println!("{:?}", Some(b));
    let v = vec![b, bytes(b"xy")];
    println!("{:?}", v);
    more();
}
#[derive(Debug)]
struct D { n: u8, inner: [u16] }
fn d(w: &[u16]) -> &D { unsafe { &*(w as *const [u16] as *const D) } }
fn more() {
    let w = [7u16, 1, 2, 3];
    println!("{:?} {:#?}", d(&w[..3]), Some(d(&w[..2])));
}
