//@ milestone: M6
// Fuzz C: a cast, or a `{:x}` argument, of a call whose return type a
// bound's projection decides (`F: Fn(A) -> R`, `T: Tr<O = R>`).
struct H<F> { f: F }
impl<F> H<F> {
    fn run<A, R>(&self, a: A) -> R where F: Fn(A) -> R { (self.f)(a) }
}
trait Tr { type O; fn go(&self) -> Self::O; }
impl Tr for u8 { type O = u8; fn go(&self) -> u8 { *self + 1 } }
fn run2<A, R, F: Fn(A) -> R>(f: &F, a: A) -> R { f(a) }
fn run3<T: Tr<O = R>, R>(t: T) -> R { t.go() }
fn main() {
    let h = H { f: |x: u8| x + 1 };
    let a = h.run(5u8) as u64;
    let b = run3(5u8) as u64;
    println!("{} {}", a, b);
    println!("{:x}", h.run(10u8));
    let c = |x: u8| x as u16 * 300;
    println!("{:x} {}", run2(&c, 5u8), run2(&c, 6u8) as i8);
}
