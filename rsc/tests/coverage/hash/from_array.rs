//@ rank: 2
//@ item: `HashMap::from([(k, v), ..])`, `HashSet::from([..])` (G3)
//@ src: std
use std::collections::{HashMap, HashSet};
fn main() {
    let m = HashMap::from([("a", 1), ("b", 2)]);
    let s = HashSet::from([3, 1, 3]);
    let mut keys: Vec<_> = m.keys().copied().collect();
    keys.sort();
    println!("{:?} {} {} {}", keys, m["b"], s.len(), s.contains(&1));
}
