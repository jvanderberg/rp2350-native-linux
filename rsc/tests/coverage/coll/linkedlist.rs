//@ rank: 4
//@ item: LinkedList
//@ src: std
use std::collections::LinkedList;
fn main() {
    let mut l = LinkedList::new();
    l.push_back(2);
    l.push_back(3);
    l.push_front(1);
    println!("{:?} {}", l, l.len());
    println!("{:?} {:?}", l.pop_front(), l);
}
