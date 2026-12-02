//@ milestone: M6
//@ std-lite: oracle-only
// G111: VecDeque<T>'s by-value IntoIterator (Z's min repro first): for,
// both ends, len, Debug, and what is left dropped with the iterator.
use std::collections::VecDeque;
struct D(u8);
impl Drop for D {
    fn drop(&mut self) {
        println!("drop {}", self.0);
    }
}
fn main() {
    let mut q: VecDeque<u8> = VecDeque::new();
    q.push_back(1);
    q.push_front(0);
    println!("{:?}", q.into_iter().collect::<Vec<u8>>());
    let mut q = VecDeque::new();
    for i in 0..6u8 {
        if i % 2 == 0 { q.push_back(i) } else { q.push_front(i) }
    }
    let mut it = q.clone_items().into_iter();
    println!("{:?} {:?} {} {:?}", it.next(), it.next_back(), it.len(), it);
    let mut sum = 0;
    for x in q {
        sum += x;
    }
    println!("{}", sum);
    let mut d = VecDeque::new();
    for i in 0..5u8 {
        d.push_front(D(i));
    }
    let mut it = d.into_iter();
    let first = it.next().map(|x| x.0);
    let last = it.next_back().map(|x| x.0);
    println!("{:?} {:?}", first, last);
    drop(it);
    println!("end");
}
trait CloneItems {
    fn clone_items(&self) -> Self;
}
impl CloneItems for VecDeque<u8> {
    fn clone_items(&self) -> VecDeque<u8> {
        let mut c = VecDeque::new();
        for x in self.iter() {
            c.push_back(*x);
        }
        c
    }
}
