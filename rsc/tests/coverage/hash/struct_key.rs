//@ rank: 2
//@ item: a #[derive(Hash, PartialEq, Eq)] struct as a key
//@ src: Book 8.3
use std::collections::{HashMap, HashSet};
#[derive(Debug, Hash, PartialEq, Eq, Clone, Copy)]
struct Pos { x: i32, y: i32 }
#[derive(Debug, Hash, PartialEq, Eq)]
enum Kind { Wall, Floor(u8) }
fn main() {
    let mut seen = HashSet::new();
    seen.insert(Pos { x: 1, y: 2 });
    seen.insert(Pos { x: 1, y: 2 });
    seen.insert(Pos { x: 0, y: 0 });
    let mut m = HashMap::new();
    m.insert(Kind::Floor(3), "f");
    m.insert(Kind::Wall, "w");
    println!("{} {} {:?}", seen.len(), seen.contains(&Pos { x: 0, y: 0 }), m.get(&Kind::Floor(3)));
}
