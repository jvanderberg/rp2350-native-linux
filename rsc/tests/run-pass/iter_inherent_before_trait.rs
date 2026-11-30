//@ milestone: M6
// G121: an inherent method (Option::as_ref) beside a trait one of the
// same name with forwarding impls (AsRef's shape): at `&mut Option<_>`
// the trait's `impl for &mut T where T: AsR<U>` can't apply (no
// `Option<_>: AsR<_>`), so Option's own is found one step on.
trait AsR<T: ?Sized> { fn as_ref(&self) -> &T; }
impl<T: ?Sized + AsR<U>, U: ?Sized> AsR<U> for &T { fn as_ref(&self) -> &U { (**self).as_ref() } }
impl<T: ?Sized + AsR<U>, U: ?Sized> AsR<U> for &mut T { fn as_ref(&self) -> &U { (**self).as_ref() } }
impl AsR<str> for String { fn as_ref(&self) -> &str { self } }
struct Node { v: i32, next: Option<Box<Node>> }
fn len(mut cur: &Option<Box<Node>>) -> i32 { let mut n = 0; while let Some(b) = cur.as_ref() { n += b.v; cur = &b.next; } n }
fn main() {
    let t = Some(Box::new(Node { v: 1, next: Some(Box::new(Node { v: 2, next: None })) }));
    println!("{}", t.as_ref().unwrap().v);
    let r = &t;
    println!("{}", r.as_ref().map_or(0, |n| n.v));
    let mut m = Some(5);
    let mr = &mut m;
    println!("{:?}", mr.as_ref());
    println!("{}", len(&t));
    let s = String::from("hi");
    let x: &str = <String as AsR<str>>::as_ref(&s);
    let mut o: Option<String> = None;
    let om = &mut o;
    println!("{} {:?} {:?}", x, om.as_ref().map(|s| s.len()), (&mut Some(2.5)).as_ref());
}
