//@ rank: 2
//@ item: collect into HashMap and HashSet
//@ src: std
use std::collections::{HashMap, HashSet};
fn main() {
    let m: HashMap<&str, i32> = vec![("a", 1), ("b", 2)].into_iter().collect();
    let s: HashSet<char> = "hello".chars().collect();
    let idx: HashMap<char, usize> = "abc".chars().enumerate().map(|(i, c)| (c, i)).collect();
    println!("{} {} {} {}", m["b"], s.len(), s.contains(&'l'), idx[&'c']);
}
