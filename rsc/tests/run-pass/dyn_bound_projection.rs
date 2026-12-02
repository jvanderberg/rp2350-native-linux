//@ milestone: M6
// G137: a method of `impl<I: Src + ?Sized> Src for Bx<I>` (type Out =
// I::Out) on a Bx<dyn Src<Out = u32>>: the dyn's own Out.
trait Src { type Out; fn get(&mut self) -> Option<Self::Out>; }
struct C(u32);
impl Src for C { type Out = u32; fn get(&mut self) -> Option<u32> { self.0 += 1; Some(self.0) } }
struct Bx<T: ?Sized>(Box<T>);
impl<I: Src + ?Sized> Src for Bx<I> { type Out = I::Out; fn get(&mut self) -> Option<I::Out> { self.0.get() } }
fn main() {
    let mut b: Bx<dyn Src<Out = u32>> = Bx(Box::new(C(0)));
    let x = b.get();
    println!("{:?}", x);
}
