//@ milestone: M6
//@ std-lite: oracle-only
// HashMap and HashSet: insert (the old value back), get, get_mut,
// contains_key, remove, the entry API, len, clear, Index, String keys
// looked up by &str, and iteration. The output never depends on the
// iteration order, which isn't rustc's: sums, counts and sorted keys only.

use std::collections::{HashMap, HashSet};

fn sorted_keys(m: &HashMap<String, u32>) -> Vec<String> {
    let mut v = Vec::new();
    let mut it = m.keys();
    loop {
        match it.next() {
            Some(k) => v.push(k.clone()),
            None => break,
        }
    }
    v.sort();
    v
}

fn main() {
    let mut m: HashMap<u32, String> = HashMap::new();
    println!("{} {}", m.len(), m.is_empty());
    println!("{:?}", m.insert(1, String::from("one")));
    println!("{:?}", m.insert(2, String::from("two")));
    println!("{:?}", m.insert(1, String::from("uno")));
    println!("{:?} {:?} {}", m.get(&1), m.get(&3), m.contains_key(&2));
    if let Some(s) = m.get_mut(&2) {
        s.push_str("!");
    }
    println!("{} {}", m[&2], m.len());
    println!("{:?} {:?} {}", m.remove(&1), m.remove(&1), m.len());
    m.clear();
    println!("{} {}", m.len(), m.is_empty());

    // many keys: growth, removal, lookups
    let mut sq: HashMap<u32, u32> = HashMap::with_capacity(4);
    let mut i = 0;
    while i < 1000 {
        sq.insert(i, i * i);
        i += 1;
    }
    i = 0;
    while i < 1000 {
        if i % 3 == 0 {
            sq.remove(&i);
        }
        i += 1;
    }
    let mut hits = 0;
    let mut total: u64 = 0;
    i = 0;
    while i < 1100 {
        if let Some(v) = sq.get(&i) {
            hits += 1;
            total += *v as u64;
        }
        i += 1;
    }
    println!("{} {} {}", sq.len(), hits, total);
    let mut vsum: u64 = 0;
    let mut it = sq.values();
    loop {
        match it.next() {
            Some(v) => vsum += *v as u64,
            None => break,
        }
    }
    println!("{}", vsum == total);

    // word counts with the entry API, keys looked up by &str
    let text = "the cat and the dog and the bird";
    let mut counts: HashMap<String, u32> = HashMap::new();
    let mut start = 0;
    let b = text.as_bytes();
    let mut j = 0;
    while j <= b.len() {
        if j == b.len() || b[j] == b' ' {
            let w = &text[start..j];
            *counts.entry(String::from(w)).or_insert(0) += 1;
            start = j + 1;
        }
        j += 1;
    }
    println!("{} {:?} {:?} {:?}", counts.len(), counts.get("the"), counts.get("and"), counts.get("fish"));
    println!("{:?}", sorted_keys(&counts));
    *counts.entry(String::from("fish")).or_default() += 7;
    println!("{}", counts["fish"]);
    match counts.entry(String::from("cat")) {
        std::collections::hash_map::Entry::Occupied(mut e) => {
            *e.get_mut() += 10;
            println!("occupied {} {}", e.key(), e.get());
        }
        std::collections::hash_map::Entry::Vacant(_) => println!("vacant"),
    }
    let one: HashMap<&str, i32> = {
        let mut o = HashMap::new();
        o.insert("k", -1);
        o
    };
    println!("{:?}", one);

    // HashSet
    let mut s: HashSet<i32> = HashSet::new();
    let xs = [5, 3, 5, 1, 3, 9];
    let mut k = 0;
    while k < xs.len() {
        println!("insert {} {}", xs[k], s.insert(xs[k]));
        k += 1;
    }
    println!("{} {} {} {}", s.len(), s.contains(&3), s.contains(&4), s.remove(&5));
    let mut sum = 0;
    let mut it = s.iter();
    loop {
        match it.next() {
            Some(x) => sum += *x,
            None => break,
        }
    }
    println!("{} {}", sum, s.len());
}
