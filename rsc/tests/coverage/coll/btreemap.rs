//@ rank: 2
//@ item: BTreeMap insert, get, sorted iteration, entry
//@ src: std
use std::collections::BTreeMap;
fn main() {
    let mut m = BTreeMap::new();
    for w in "the quick brown fox jumps over the lazy dog the end".split(' ') {
        *m.entry(w).or_insert(0) += 1;
    }
    for (k, v) in &m { print!("{k}:{v} "); }
    println!();
    println!("{:?}", m.get("the"));
    let r = m.remove("fox");
    println!("{:?} {}", r, m.len());
    println!("{:?}", m);
}
