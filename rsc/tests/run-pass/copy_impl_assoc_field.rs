//@ milestone: M6
// G129: `impl<R: Resources> Copy for BufferHandle<R>` whose field is
// `<R as Resources>::Buffer` (`type Buffer: Copy`): Copy whatever R is,
// in a generic body too (`*self` in clone, a copy in `twice`).
trait Resources {
    type Buffer: Copy;
    fn name(&self) -> &'static str { "res" }
}
struct BufferHandle<R: Resources> {
    raw: <R as Resources>::Buffer,
}
impl<R: Resources> Copy for BufferHandle<R> {}
impl<R: Resources> Clone for BufferHandle<R> {
    fn clone(&self) -> BufferHandle<R> { *self }
}
fn twice<R: Resources>(h: BufferHandle<R>) -> (BufferHandle<R>, BufferHandle<R>) { (h, h) }
enum Res {}
impl Resources for Res {
    type Buffer = u32;
}
struct Big;
impl Resources for Big {
    type Buffer = (u8, i64);
}
fn main() {
    let b: BufferHandle<Res> = BufferHandle { raw: 1 };
    let c = b;
    assert_eq!(c.raw, b.raw);
    let (x, y) = twice(b.clone());
    println!("{} {} {}", c.raw, x.raw + y.raw, b.raw);
    let g: BufferHandle<Big> = BufferHandle { raw: (7, -3) };
    let h = g;
    println!("{:?} {:?}", g.raw, h.clone().raw);
}
