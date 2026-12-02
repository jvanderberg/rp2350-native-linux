//@ rank: 1
//@ item: HashMap<String, i32> looked up by &str
//@ src: Book 8.3
use std::collections::HashMap;
fn main() {
    let mut m: HashMap<String, i32> = HashMap::new();
    m.insert("one".to_string(), 1);
    m.insert(String::from("two"), 2);
    let k = "two";
    println!("{:?} {:?} {}", m.get("one"), m.get(k), m.contains_key(&"three".to_string()));
    if let Some(v) = m.get_mut("one") { *v += 10; }
    println!("{}", m["one"]);
}
