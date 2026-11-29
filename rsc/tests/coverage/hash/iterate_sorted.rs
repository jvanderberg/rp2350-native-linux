//@ rank: 1
//@ item: iterate, collect and sort the keys for printing
//@ src: Book 8.3
use std::collections::HashMap;
fn main() {
    let mut m = HashMap::new();
    m.insert("c", 3);
    m.insert("a", 1);
    m.insert("b", 2);
    let mut keys: Vec<&&str> = m.keys().collect();
    keys.sort();
    for k in keys { print!("{k}={} ", m[k]); }
    println!();
    let mut pairs: Vec<(&str, i32)> = m.iter().map(|(k, v)| (*k, *v)).collect();
    pairs.sort_by(|a, b| b.1.cmp(&a.1));
    println!("{:?}", pairs);
    let mut total = 0;
    for (_, v) in &m { total += v; }
    println!("{total}");
}
