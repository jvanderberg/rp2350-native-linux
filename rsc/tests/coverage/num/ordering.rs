//@ rank: 2
//@ item: Ordering::then, then_with, reverse, cmp::Reverse in a sort key
//@ src: std
use std::cmp::{Ordering, Reverse};
fn main() {
    let o = 1.cmp(&1).then(2.cmp(&1));
    let p = 1.cmp(&2).then_with(|| 9.cmp(&0));
    println!("{:?} {:?} {:?}", o, p, o.reverse());
    println!("{} {}", Ordering::Less.is_lt(), Ordering::Equal.is_ge());
    let mut v = vec![3, 1, 2];
    v.sort_by_key(|&x| Reverse(x));
    println!("{:?} {}", v, Reverse(1) > Reverse(2));
}
