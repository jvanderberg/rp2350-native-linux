//@ rank: 3
//@ item: arrays as keys: `HashMap<[i32; 2], _>`, `HashSet<[u8; 3]>` (Hash for [T; N], G3)
//@ src: AoC-style grids
use std::collections::{HashMap, HashSet};
fn main() {
    let mut seen: HashSet<[i32; 2]> = HashSet::new();
    for p in [[0, 0], [1, 0], [0, 0]] { seen.insert(p); }
    let mut cost: HashMap<[u8; 3], u32> = HashMap::new();
    *cost.entry([1, 2, 3]).or_insert(0) += 5;
    *cost.entry([1, 2, 3]).or_insert(0) += 1;
    println!("{} {:?}", seen.len(), cost.get(&[1, 2, 3]));
}
