//@ milestone: M6
//@ std-lite: 32-bit-only
// G43: iter::once, iter::repeat and iter::empty.
use std::iter;
fn main() {
    let v: Vec<i32> = iter::once(0).chain(vec![1, 2, 3]).chain(iter::once(4)).collect();
    println!("{:?} {}", v, v.capacity());
    let line: String = iter::repeat('=').take(12).collect();
    println!("{} {}", line, line.len());
    let row: Vec<Vec<u8>> = iter::repeat(vec![0u8; 3]).take(2).collect();
    println!("{:?} {}", row, row.capacity());
    let e: Vec<String> = iter::empty().collect();
    let mut o = iter::once("x");
    println!("{:?} {:?} {:?} {:?}", e, o.size_hint(), o.next_back(), o.next());
    let mut r = iter::repeat(7u8);
    println!("{:?} {:?} {:?}", r.nth(1000), r.next_back(), r.size_hint());
    let mut em = iter::empty::<u8>();
    println!("{:?} {:?} {}", em.next(), em.size_hint(), em.len());
    let z: Vec<(char, i32)> = "abc".chars().zip(iter::repeat(1)).collect();
    println!("{:?}", z);
}
