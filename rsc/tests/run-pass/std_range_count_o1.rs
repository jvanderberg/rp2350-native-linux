//@ milestone: M6
//@ std-lite: 32-bit-only
// G106: a range's count, last, min, max, nth and len are O(1), as core's
// (these would take minutes one step at a time).
fn main() {
    println!("{}", (2usize..=3867725210).count());
    println!("{}", (7u32..4000000000).count());
    println!("{:?} {:?}", (1u64..=u64::MAX).last(), (5i64..i64::MAX).max());
    println!("{:?} {:?}", (-3i32..=2000000000).min(), (3u8..3).max());
    let mut r = 0u64..10000000000;
    println!("{:?} {:?} {:?}", r.nth(3999999990), r.next(), r.size_hint());
    let mut c = (0u32..3000000000).chain(10..12);
    println!("{:?} {:?}", c.nth(3000000001), c.next());
    println!("{:?}", (0usize..4000000000).rev().nth(3999999999));
    println!("{}", (0u16..=0).count() + (1u16..=0).count());
}
