//@ milestone: M6
//@ std-lite: oracle-only
// G174: std::collections::LinkedList: the probe (push at both ends,
// Debug, len, pop_front), front/back and their _mut, pop_back on empty,
// append, contains, iter/iter_mut/into_iter (both ends), collect, Clone,
// ==, Default, {:#?}, and a drop order check.
use std::collections::LinkedList;

#[derive(Debug, Clone, PartialEq)]
struct D(u8);
impl Drop for D {
    fn drop(&mut self) {
        println!("drop {}", self.0);
    }
}

fn main() {
    let mut l = LinkedList::new();
    l.push_back(2);
    l.push_back(3);
    l.push_front(1);
    println!("{:?} {}", l, l.len());
    println!("{:?} {:?}", l.pop_front(), l);
    if let Some(x) = l.front_mut() {
        *x *= 10;
    }
    *l.back_mut().unwrap() += 1;
    println!("{:?} {:?} {:?} {}", l.front(), l.back(), l, l.contains(&4));
    let mut m: LinkedList<i32> = (5..8).collect();
    l.append(&mut m);
    println!("{:?} {} {}", l, m.len(), m.is_empty());
    for x in l.iter_mut() {
        *x -= 1;
    }
    let back: Vec<i32> = l.iter().rev().cloned().collect();
    println!("{:?} {:?}", back, l.clone() == l);
    let mut e: LinkedList<String> = LinkedList::default();
    println!("{:?} {:?}", e.pop_back(), e.front());
    println!("{:?}", e.back_mut());
    println!("{:#?}", e);
    e.push_back(String::from("a"));
    println!("{:#?}", e);
    let s: i32 = l.into_iter().sum();
    println!("{}", s);
    let mut d = LinkedList::new();
    d.push_back(D(1));
    d.push_front(D(0));
    d.push_back(D(2));
    let c = d.clone();
    println!("{}", c == d);
    drop(d.pop_front());
    drop(c);
    println!("end");
}
