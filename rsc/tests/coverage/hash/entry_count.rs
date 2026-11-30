//@ rank: 1
//@ item: *map.entry(k).or_insert(0) += 1 word count
//@ src: Book 8.3
use std::collections::HashMap;
fn main() {
    let text = "hello world wonderful world hello world";
    let mut map = HashMap::new();
    for word in text.split_whitespace() {
        let count = map.entry(word).or_insert(0);
        *count += 1;
    }
    let mut v: Vec<_> = map.iter().collect();
    v.sort();
    println!("{:?}", v);
    let mut letters: HashMap<char, usize> = HashMap::new();
    for c in "banana".chars() { *letters.entry(c).or_insert(0) += 1; }
    println!("{} {}", letters[&'a'], letters[&'n']);
}
