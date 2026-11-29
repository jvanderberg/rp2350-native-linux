//@ rank: 2
//@ item: collect() pairs into a HashMap, HashMap::from([..])
//@ src: std
use std::collections::HashMap;
fn main() {
    let teams = vec![String::from("Blue"), String::from("Yellow")];
    let scores = vec![10, 50];
    let m: HashMap<_, _> = teams.iter().zip(scores.iter()).collect();
    let n = HashMap::from([("a", 1), ("b", 2)]);
    let mut v: Vec<_> = n.into_iter().collect();
    v.sort();
    println!("{} {:?}", m[&String::from("Yellow")], v);
}
