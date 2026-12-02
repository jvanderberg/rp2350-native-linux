//@ milestone: M6
// G42: Ordering::then_with (and then, reverse), as a sort by two keys
// uses them; then_with's closure runs only on Equal.
use std::cmp::Ordering;
fn main() {
    let mut v = vec![("bob", 3), ("amy", 5), ("cat", 3), ("dan", 5), ("eve", 1)];
    v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
    println!("{:?}", v);
    let mut calls = 0;
    let r = Ordering::Less.then_with(|| { calls += 1; Ordering::Greater });
    let e = Ordering::Equal.then_with(|| { calls += 1; Ordering::Greater });
    println!("{:?} {:?} {} {:?} {:?}", r, e, calls, Ordering::Equal.then(Ordering::Less), Ordering::Less.reverse());
}
