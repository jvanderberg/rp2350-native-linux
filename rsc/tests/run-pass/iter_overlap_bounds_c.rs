//@ milestone: M6
// own trait, no std: Conv<T> for T beside a bounded blanket for one type
trait MyErr {}
trait Conv<T> { fn conv(t: T) -> Self; }
impl<T> Conv<T> for T { fn conv(t: T) -> T { t } }
struct Bx(u32);
struct A;
impl MyErr for A {}
impl<E: MyErr> Conv<E> for Bx { fn conv(_: E) -> Bx { Bx(1) } }
fn main() {
    let b = <Bx as Conv<A>>::conv(A);
    let d = <u8 as Conv<u8>>::conv(3);
    println!("{} {}", b.0, d);
}
