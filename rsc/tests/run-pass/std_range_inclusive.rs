//@ milestone: M6
//@ std-lite: oracle-only
// RangeInclusive with core 1.97's `exhausted`: built by `new` (rsc's
// `a..=b` hook is S's), drained from both ends, nth past the end,
// contains and Debug once exhausted. Expected to fail until rsc maps
// `std::ops::RangeInclusive` to std-lite's (iter.rs); through
// `std::iter::RangeInclusive` it prints the oracle's output.
use std::ops::RangeInclusive;
fn main() {
    let mut r = RangeInclusive::new(1u8, 3);
    println!("{:?} {:?} {} {}", r, r.size_hint(), r.len(), r.is_empty());
    println!("{:?} {:?} {:?}", r.next(), r.next_back(), r.next());
    println!("{:?} {} {}", r, r.is_empty(), r.contains(&2));
    println!("{:?}", r.next());
    let mut e = RangeInclusive::new(5i32, 4);
    println!("{:?} {} {:?}", e.next(), e.is_empty(), e.size_hint());
    let mut n = RangeInclusive::new(10u32, 15);
    let (a, b, c) = (n.nth(2), n.nth_back(1), n.nth(1));
    println!("{:?} {:?} {:?} {:?}", a, b, c, n);
    let d = n.nth(0);
    println!("{:?} {:?}", d, n);
    let mut m = RangeInclusive::new(0u64, 3);
    let x = m.nth(3);
    println!("{:?} {:?} {} {}", x, m, m.contains(&3), m.contains(&0));
    let v: Vec<i16> = RangeInclusive::new(-2i16, 2).rev().collect();
    let s: u32 = RangeInclusive::new(1u32, 10).sum();
    println!("{:?} {} {} {:?}", v, s, RangeInclusive::new(3usize, 7).count(), RangeInclusive::new(1, 4).into_inner());
    let a = RangeInclusive::new(2, 6);
    println!("{} {} {:?} {:?}", a == RangeInclusive::new(2, 6), a.contains(&6), a.start(), a.end());
    let mut t = RangeInclusive::new(u8::MAX - 1, u8::MAX);
    let (a, b, c) = (t.next(), t.next(), t.next());
    println!("{:?} {:?} {:?} {:?}", a, b, c, t);
}
