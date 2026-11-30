//@ milestone: M6
// G104: a hand-written `impl Copy` (an ICE before): non-generic and
// generic, with a derived or a hand-written Clone; the value is copied.
#[derive(Clone, Debug)]
struct W(u8);
impl Copy for W {}

#[derive(Debug)]
struct P<T> { a: T, b: T }
impl<T: Clone> Clone for P<T> { fn clone(&self) -> P<T> { P { a: self.a.clone(), b: self.b.clone() } } }
impl<T: Copy> Copy for P<T> {}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Dir { N, S }
struct Unit;
impl Clone for Unit { fn clone(&self) -> Unit { *self } }
impl Copy for Unit {}

fn twice<T: Copy>(x: T) -> (T, T) { (x, x) }
fn main() {
    let a = W(1);
    let b = a;
    println!("{:?} {:?}", a, b);
    let p = P { a: 2i32, b: 3 };
    let q = p;
    println!("{:?} {:?} {:?}", p, q, twice(p).1);
    let d = Dir::N;
    let e = d;
    println!("{:?} {:?} {}", d, e, d == Dir::S);
    let u = Unit;
    let _v = u;
    let _w = u.clone();
    println!("{:?}", twice(W(7)));
}
