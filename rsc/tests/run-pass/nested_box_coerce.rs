//@ milestone: M6
// G223: a call's expected type gives its arguments theirs where a dyn
// is in it (rustc's expected_inputs_for_expected_output): the inner
// `Box::new` of `Box::new(Box::new(7..9))` at `Box<Box<dyn Iterator>>`
// is checked at `Box<dyn Iterator>`, so it coerces there; at a fn's
// parameter and through a user generic fn too. An unsized one (the
// inner call's `T = dyn ..`) stays a hint.
trait Sh {
    fn area(&self) -> u32;
}
struct Sq(u32);
impl Sh for Sq {
    fn area(&self) -> u32 { self.0 * self.0 }
}
fn wrap<T>(t: T) -> Option<T> { Some(t) }
fn f(b: Box<Box<dyn Iterator<Item = u32>>>) -> usize { b.count() }
fn main() {
    let mut bb: Box<Box<dyn Iterator<Item = u32>>> = Box::new(Box::new(7..9));
    println!("{:?} {:?}", bb.next(), bb.last());
    println!("{}", f(Box::new(Box::new(1..4))));
    let w: Option<Box<dyn Sh>> = wrap(Box::new(Sq(3)));
    println!("{}", w.map_or(0, |s| s.area()));
    let b: Box<dyn Sh> = Box::new(Sq(2));
    let v: Vec<Box<dyn Sh>> = vec![Box::new(Sq(4)), b];
    println!("{:?}", v.iter().map(|s| s.area()).collect::<Vec<u32>>());
}
