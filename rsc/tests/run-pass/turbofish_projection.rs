//@ milestone: M5
// A method turbofish names only the method's own type parameters, not those
// its bounds' associated types add (`F::E` in the signature): inherent and
// trait methods, as free fns already did.
trait T { type E; fn make(n: u32) -> Self::E; }
impl T for i32 { type E = u8; fn make(n: u32) -> u8 { n as u8 + 1 } }
impl T for bool { type E = u64; fn make(n: u32) -> u64 { n as u64 * 1000 } }
struct W(u32);
impl W {
    fn g<F: T>(&self) -> F::E { F::make(self.0) }
    fn h<F: T, G: T>(&self) -> (F::E, G::E) { (F::make(self.0), G::make(self.0 + 1)) }
}
trait Get { fn get<F: T>(&self) -> F::E; }
impl Get for W { fn get<F: T>(&self) -> F::E { F::make(self.0 * 2) } }
fn free<F: T>(n: u32) -> F::E { F::make(n) }
fn main() {
    let w = W(4);
    let a = w.g::<i32>();
    let b = w.g::<bool>();
    let (c, d) = w.h::<bool, i32>();
    let e = w.get::<i32>();
    let f = free::<bool>(7);
    println!("{} {} {} {} {} {}", a, b, c, d, e, f);
}
