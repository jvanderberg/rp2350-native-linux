//@ milestone: M6
// two Froms for one type: a bounded blanket and a concrete one whose type isn't MyErr
trait MyErr {}
struct Bx(u32);
struct A;
impl MyErr for A {}
impl<E: MyErr> From<E> for Bx {
    fn from(_: E) -> Bx { Bx(1) }
}
impl From<u8> for Bx {
    fn from(x: u8) -> Bx { Bx(x as u32 + 10) }
}
fn main() {
    let b: Bx = A.into();
    let c: Bx = 5u8.into();
    println!("{} {}", b.0, c.0);
}
