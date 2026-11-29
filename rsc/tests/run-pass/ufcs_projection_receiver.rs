//@ milestone: M5
// H's report: a UFCS trait call whose result is a projection
// (`Deref::deref(self)`: `&<W<T> as Deref>::Target`) as a method receiver:
// the pending obligation is selected first, so `.clone()` finds `T`'s.
use std::ops::Deref;
struct W<T> { x: T }
impl<T> Deref for W<T> { type Target = T; fn deref(&self) -> &T { &self.x } }
impl<T: Clone> Clone for W<T> {
    fn clone(&self) -> W<T> { W { x: Deref::deref(self).clone() } }
}
fn f(w: &W<u8>) -> u8 { *Deref::deref(w) + 1 }
fn main() { let w = W { x: 3u32 }; println!("{} {}", w.clone().x, f(&W { x: 1 })); }
