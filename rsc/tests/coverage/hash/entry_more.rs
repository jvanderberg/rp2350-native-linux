//@ rank: 2
//@ item: or_insert_with, or_default, and_modify
//@ src: std
use std::collections::HashMap;
fn main() {
    let mut m: HashMap<&str, Vec<i32>> = HashMap::new();
    m.entry("a").or_insert_with(Vec::new).push(1);
    m.entry("a").or_default().push(2);
    let mut c: HashMap<&str, i32> = HashMap::new();
    for w in ["x", "y", "x"] {
        c.entry(w).and_modify(|n| *n += 1).or_insert(1);
    }
    println!("{:?} {} {}", m["a"], c["x"], c["y"]);
}
