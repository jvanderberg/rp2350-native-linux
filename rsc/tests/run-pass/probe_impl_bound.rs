//@ milestone: M6
// G220: the method probe drops a trait method whose impl's where-clause
// fails at the receiver: `impl<I: Marker + ?Sized> It for Box<I>` at a
// `Box<{integer}>` (no Marker for an integer) leaves Ord::cmp by autoref;
// at a Box of a Marker type, It::cmp is taken.
use std::cmp::Ordering;
trait It {
    fn cmp<O>(self, _o: O) -> u8 where Self: Sized { 1 }
}
trait Marker {}
struct M;
impl Marker for M {}
impl<I: Marker + ?Sized> It for Box<I> {}
fn main() {
    let a = Box::new(3);
    let b = Box::new(7);
    let o: Ordering = a.cmp(&b);
    println!("{:?}", o);
    let c = Box::new(9i64);
    println!("{:?}", c.cmp(&Box::new(2)));
    let m = Box::new(M);
    println!("{}", m.cmp(0u8));
}
