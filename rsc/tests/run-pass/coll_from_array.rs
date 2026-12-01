//@ milestone: M6
// G36: From<[T; N]> (and .into()) for VecDeque, BTreeMap, BTreeSet and
// BinaryHeap, compiler-known as their FromIterator (A's repro)
use std::collections::{BTreeMap, BTreeSet, BinaryHeap, HashMap, HashSet, VecDeque};
fn main() {
    let v = Vec::from([3, 1, 2]);                                  // works (compiler-known)
    let w: Vec<&str> = ["a", "b"].into();                          // works?
    let hs = HashSet::from([1, 1, 2]);                             // works
    let hm = HashMap::from([(1, 'a')]);                            // works
    println!("{:?} {:?} {} {:?}", v, w, hs.len(), hm.get(&1));
    let mut q = VecDeque::from([1, 2]);                            // G36
    q.push_front(0);
    println!("{:?} {}", q, q.capacity() >= 3);
    let bm = BTreeMap::from([(2, 'b'), (1, 'a'), (2, 'c')]);       // last of equal keys wins
    let bs = BTreeSet::from([3, 1, 2, 1]);
    let mut bh = BinaryHeap::from([4, 9, 1]);
    println!("{:?} {:?} {:?}", bm, bs, bh.pop());
    let q2: VecDeque<char> = ['x', 'y'].into();
    let bs2: BTreeSet<&str> = ["b", "a"].into();
    println!("{:?} {:?}", q2, bs2);
}
