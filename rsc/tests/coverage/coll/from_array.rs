//@ rank: 3
//@ item: `BTreeMap::from`, `BTreeSet::from`, `VecDeque::from`, `BinaryHeap::from` on arrays (G3, G36)
//@ src: std
use std::collections::{BTreeMap, BTreeSet, BinaryHeap, VecDeque};
fn main() {
    let m = BTreeMap::from([(2, 'b'), (1, 'a')]);
    let s = BTreeSet::from([3, 1, 2]);
    let mut q = VecDeque::from([1, 2]);
    q.push_front(0);
    let mut h = BinaryHeap::from([4, 9, 1]);
    println!("{:?} {:?} {:?} {:?}", m, s, q, h.pop());
}
