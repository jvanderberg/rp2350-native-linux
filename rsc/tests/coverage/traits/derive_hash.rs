//@ rank: 2
//@ item: #[derive(Hash)] for use in a HashSet
//@ src: Book C
use std::collections::HashSet;
#[derive(Hash, PartialEq, Eq, Debug, Clone)]
struct Tag { name: String, id: u32 }
fn main() {
    let mut s = HashSet::new();
    s.insert(Tag { name: "a".into(), id: 1 });
    s.insert(Tag { name: "a".into(), id: 1 });
    s.insert(Tag { name: "a".into(), id: 2 });
    println!("{} {}", s.len(), s.contains(&Tag { name: "a".into(), id: 2 }));
}
