//@ rank: 1
//@ item: new, insert, get, contains_key, remove, len
//@ src: Book 8.3
use std::collections::HashMap;
fn main() {
    let mut scores = HashMap::new();
    scores.insert(String::from("Blue"), 10);
    scores.insert(String::from("Yellow"), 50);
    let team = String::from("Blue");
    let score = scores.get(&team).copied().unwrap_or(0);
    println!("{score} {} {}", scores.len(), scores.contains_key("Yellow"));
    println!("{:?}", scores.insert(String::from("Blue"), 25));
    println!("{:?} {:?}", scores.remove("Yellow"), scores.remove("Red"));
    println!("{:?} {}", scores.get("Blue"), scores.is_empty());
}
