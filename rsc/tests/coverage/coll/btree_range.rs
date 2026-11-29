//@ rank: 3
//@ item: BTreeMap::range, first_key_value, last_key_value
//@ src: std
use std::collections::BTreeMap;
fn main() {
    let m: BTreeMap<u32, &str> = [(10, "a"), (20, "b"), (30, "c"), (40, "d")].into_iter().collect();
    for (k, v) in m.range(15..=30) { print!("{k}{v} "); }
    println!();
    println!("{:?} {:?}", m.first_key_value(), m.last_key_value());
    println!("{:?}", m.range(..25).next_back());
    println!("{:?}", m.keys().rev().collect::<Vec<_>>());
}
