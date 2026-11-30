//@ milestone: M6
//@ std-lite: oracle-only
// G71: std::ops::Bound and std::ops::RangeBounds by path (S's ops
// binding, 65bb0e3a): a user fn generic over RangeBounds, Bound pairs.
use std::ops::{Bound, RangeBounds};

fn span<R: std::ops::RangeBounds<usize>>(r: R, len: usize) -> (usize, usize) {
    let lo = match r.start_bound() {
        Bound::Included(&s) => s,
        Bound::Excluded(&s) => s + 1,
        Bound::Unbounded => 0,
    };
    let hi = match r.end_bound() {
        Bound::Included(&e) => e + 1,
        Bound::Excluded(&e) => e,
        Bound::Unbounded => len,
    };
    (lo, hi)
}

fn main() {
    println!("{:?} {:?} {:?} {:?}", span(2..5, 10), span(3.., 10), span(..=4, 10), span(.., 10));
    let b = (std::ops::Bound::Excluded(1), Bound::Included(3));
    println!("{:?} {} {}", span(b, 10), b.contains(&1), b.contains(&3));
    let mut v: Vec<u8> = (0..8).collect();
    let d: Vec<u8> = v.drain((Bound::Excluded(2), Bound::Unbounded)).collect();
    println!("{:?} {:?}", d, v);
    println!("{:?} {:?}", Bound::Included(5).map(|x| x * 2), Bound::<u8>::Unbounded);
    println!("{}", (1..=3).contains(&3) && RangeBounds::contains(&(..3), &2));
}
