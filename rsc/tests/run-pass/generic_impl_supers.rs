//@ milestone: M5
// A generic impl of a trait with a supertrait (`impl<T: Eq> Eq for W<T>`
// beside `impl<T: PartialEq> PartialEq for W<T>`): the supertrait holds
// at the impl's own `W<T>`, and in a generic body at its `W<T>`. Then a
// derive over it (rustc_pattern_issue_110508's shape, Vec there).
struct W<T> {
    v: T,
}
impl<T: PartialEq> PartialEq for W<T> {
    fn eq(&self, o: &W<T>) -> bool {
        self.v == o.v
    }
}
impl<T: Eq> Eq for W<T> {}
trait Q: PartialEq {
    fn q(&self) -> u8;
}
impl<T: PartialEq> Q for W<T> {
    fn q(&self) -> u8 {
        7
    }
}
#[derive(PartialEq, Eq)]
struct D {
    w: W<()>,
}
fn same<T: Eq>(a: &W<T>, b: &W<T>) -> bool {
    a == b
}
fn qq<T: Q>(a: &T) -> u8 {
    if a == a { a.q() } else { 0 }
}
fn main() {
    let a = W { v: 1u8 };
    let b = W { v: 1u8 };
    let c = W { v: 2u8 };
    println!("{} {} {} {}", a == b, a != c, same(&a, &c), qq(&b));
    let d = D { w: W { v: () } };
    println!("{}", d == D { w: W { v: () } });
}
