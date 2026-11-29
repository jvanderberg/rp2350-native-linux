//@ milestone: M5
// A comparison through PartialEq/PartialOrd borrows its operands: `a ==
// W { .. }` (a temporary on the right) does not move `a`; nor does `n <
// mk(2)`, a tuple or an array of temporaries.
struct W<T> { v: T }
impl<T: PartialEq> PartialEq for W<T> { fn eq(&self, o: &W<T>) -> bool { self.v == o.v } }
impl<T: PartialOrd> PartialOrd for W<T> { fn partial_cmp(&self, o: &W<T>) -> Option<std::cmp::Ordering> { self.v.partial_cmp(&o.v) } }
#[derive(PartialEq, PartialOrd, Debug)]
struct N(u8);
#[derive(PartialEq, Debug)]
struct D(N);
fn mk(n: u8) -> N { N(n) }
fn main() {
    let a = W { v: 1u8 };
    let x = a == W { v: 2 };
    let y = a == W { v: 1 };
    let z = a < W { v: 3 };
    let t = (1, N(4));
    let u = t == (1, N(4));
    let d = D(N(5));
    let e = d == D(mk(5));
    let n = N(1);
    let f = n < mk(2) && n != N(1);
    let arr = [N(1), N(2)];
    let g = arr == [N(1), mk(2)];
    println!("{} {} {} {} {} {} {} {:?} {:?} {:?} {:?}", x, y, z, u, e, f, g, d, t.1, n, arr);
}
