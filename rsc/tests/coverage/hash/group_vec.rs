//@ rank: 2
//@ item: HashMap<K, Vec<V>> grouping with entry().or_default().push
//@ src: std
use std::collections::HashMap;
fn main() {
    let words = ["apple", "avocado", "banana", "blueberry", "cherry"];
    let mut by_letter: HashMap<char, Vec<&str>> = HashMap::new();
    for w in words {
        by_letter.entry(w.chars().next().unwrap()).or_default().push(w);
    }
    let mut keys: Vec<_> = by_letter.keys().copied().collect();
    keys.sort();
    for k in keys {
        println!("{k}: {:?}", by_letter[&k]);
    }
}
