//@ rank: 2
//@ item: keys, values, values_mut, into_iter (summed, sorted)
//@ src: std
use std::collections::HashMap;
fn main() {
    let mut m = HashMap::from([(1, 10), (2, 20), (3, 30)]);
    let ks: i32 = m.keys().sum();
    let vs: i32 = m.values().sum();
    for v in m.values_mut() { *v += 1; }
    let mut all: Vec<i32> = m.values().copied().collect();
    all.sort();
    let mut owned: Vec<(i32, i32)> = m.into_iter().collect();
    owned.sort();
    println!("{ks} {vs} {:?} {:?}", all, owned);
}
