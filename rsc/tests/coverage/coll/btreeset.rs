//@ rank: 3
//@ item: BTreeSet insert, iteration in order, range
//@ src: std
use std::collections::BTreeSet;
fn main() {
    let mut s: BTreeSet<i32> = [5, 1, 9, 3, 1].into_iter().collect();
    s.insert(4);
    println!("{:?} {} {:?} {:?}", s, s.contains(&9), s.first(), s.last());
    let mid: Vec<_> = s.range(3..6).collect();
    println!("{:?}", mid);
    let t: BTreeSet<i32> = [4, 5, 6].into();
    println!("{:?}", s.intersection(&t).collect::<Vec<_>>());
}
