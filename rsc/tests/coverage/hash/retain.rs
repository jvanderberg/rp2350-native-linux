//@ rank: 3
//@ item: retain, drain, extend
//@ src: std
use std::collections::{HashMap, HashSet};
fn main() {
    let mut m: HashMap<i32, i32> = (0..10).map(|i| (i, i * i)).collect();
    m.retain(|_, v| *v % 2 == 0);
    let mut ks: Vec<_> = m.keys().copied().collect();
    ks.sort();
    println!("{:?}", ks);
    let mut s: HashSet<i32> = HashSet::new();
    s.extend([1, 2, 3]);
    let mut d: Vec<i32> = s.drain().collect();
    d.sort();
    println!("{:?} {}", d, s.len());
}
