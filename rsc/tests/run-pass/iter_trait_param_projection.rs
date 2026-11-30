//@ milestone: M6
// G102: a trait parameter's bound's associated type (`trait T<S: Concatable>`
// returning `S::Output`): an impl's from its argument's impl, generic or not;
// a generic body's, its bounds in either order, the same type.
trait Concatable { type Output; fn cat(&self, o: &Self) -> Self::Output; }
impl Concatable for String { type Output = String; fn cat(&self, o: &Self) -> String { format!("{}{}", self, o) } }
impl Concatable for u8 { type Output = u16; fn cat(&self, o: &Self) -> u16 { *self as u16 * 256 + *o as u16 } }
trait T<S: Concatable> { fn concat(&self) -> S::Output; }
struct P<S>(S, S);
impl<S: Concatable> T<S> for P<S> { fn concat(&self) -> S::Output { self.0.cat(&self.1) } }
struct Q;
impl T<u8> for Q { fn concat(&self) -> u16 { 7 } }
fn g<X: T<S>, S: Concatable>(x: &X) -> S::Output { x.concat() }
fn h<S: Concatable, X: T<S>>(x: &X) -> S::Output { x.concat() }
fn main() {
    let p = P(String::from("a"), String::from("b"));
    println!("{}", p.concat());
    println!("{}", P(1u8, 2u8).concat());
    println!("{}", Q.concat());
    let s: String = g(&p);
    println!("{} {}", s, h::<u8, Q>(&Q));
    println!("{}", g::<Q, u8>(&Q) + 1);
}
