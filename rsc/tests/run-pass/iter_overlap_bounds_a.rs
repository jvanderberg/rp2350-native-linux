//@ milestone: M6
// a bounded blanket From<E: MyErr> beside core's From<T> for T
trait MyErr {}
struct Bx(u32);
struct A;
impl MyErr for A {}
impl<E: MyErr> From<E> for Bx {
    fn from(_: E) -> Bx { Bx(1) }
}
fn main() {
    let b: Bx = A.into();
    println!("{}", b.0);
}
