//@ milestone: M6
//@ std-lite: oracle-only
// G51: BTreeMap and BTreeSet: insert (the old key kept), get, entry,
// range and range_mut, first/last and pop_first/pop_last, retain, append,
// split_off, extract_if, the iterators both ways, Debug, Eq and Ord; the
// set operations and operators, a word count, an interval lookup.
use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Bound;

fn main() {
    let mut m = BTreeMap::new();
    for (i, w) in "the quick brown fox jumps over the lazy dog the end".split(' ').enumerate() {
        *m.entry(w).or_insert(0) += 1;
        if w.len() == 3 {
            m.entry("three").and_modify(|n| *n += 1).or_insert(i);
        }
    }
    println!("{:?}", m);
    println!("{} {:?} {:?} {}", m.len(), m.get("the"), m.get("cat"), m.contains_key("fox"));
    println!("{:?} {:?}", m.first_key_value(), m.last_key_value());
    let keys: Vec<&str> = m.keys().rev().take(3).copied().collect();
    let total: usize = m.values().sum();
    println!("{:?} {}", keys, total);
    println!("{:?}", m.range("f".."p").collect::<Vec<_>>());
    if let Entry::Occupied(e) = m.entry("lazy") {
        let k = *e.key();
        println!("{} {}", k, e.remove());
    }
    println!("{:?} {:?}", m.insert("dog", 7), m.remove("over"));
    // numbers: range forms, range_mut, pop, split_off, append
    let mut n: BTreeMap<u32, String> = (1..=10).map(|i| (i * 10, format!("v{}", i))).collect();
    for (_, v) in n.range_mut(35..=70) {
        v.push('!');
    }
    println!("{:?}", n.range(..=30).map(|(k, _)| *k).collect::<Vec<_>>());
    println!("{:?}", n.range((Bound::Excluded(40), Bound::Unbounded)).next());
    println!("{:?} {:?}", n.range(65..).next_back(), n.range(1000..).next());
    println!("{:?} {:?}", n.pop_first(), n.pop_last());
    let hi = n.split_off(&60);
    println!("{:?} | {:?}", n, hi);
    let mut extra = BTreeMap::from_iter(vec![(50, "new".to_string()), (5, "five".to_string())]);
    n.append(&mut extra);
    println!("{:?} {}", n, extra.len());
    n.retain(|k, v| {
        v.push('.');
        k % 20 != 0
    });
    println!("{:?}", n);
    let gone: Vec<(u32, String)> = n.extract_if(.., |k, _| *k > 20).collect();
    println!("{:?} {:?}", gone, n);
    if let Some(mut e) = n.first_entry() {
        e.get_mut().push('#');
    }
    println!("{:?} {:?}", n.last_entry().map(|e| e.remove()), n);
    // interval lookup: the last start at or before x
    let mut starts = BTreeMap::new();
    starts.insert(0, "low");
    starts.insert(100, "mid");
    starts.insert(500, "high");
    for x in [0, 99, 100, 499, 10000] {
        print!("{} ", starts.range(..=x).next_back().map(|(_, v)| *v).unwrap_or("-"));
    }
    println!();
    let a: BTreeMap<u8, u8> = [(1, 2), (3, 4)].iter().copied().collect();
    let b: BTreeMap<u8, u8> = [(1, 2), (3, 5)].iter().copied().collect();
    println!("{} {} {:?}", a == b, a < b, a.cmp(&b));
    let mut it = a.into_iter();
    println!("{:?} {:?} {:?}", it.next_back(), it.next(), it.next());
    // sets
    let x: BTreeSet<i32> = [5, 1, 9, 3, 7, 3].iter().copied().collect();
    let y: BTreeSet<i32> = (4..=8).collect();
    println!("{:?} {:?} {} {:?} {:?}", x, y, x.len(), x.first(), x.last());
    println!("{:?}", x.union(&y).collect::<Vec<_>>());
    println!("{:?}", x.intersection(&y).collect::<Vec<_>>());
    println!("{:?} {:?}", x.difference(&y).collect::<Vec<_>>(), y.difference(&x).collect::<Vec<_>>());
    println!("{:?}", x.symmetric_difference(&y).collect::<Vec<_>>());
    println!("{:?} {:?} {:?} {:?}", &x | &y, &x & &y, &x ^ &y, &x - &y);
    println!("{} {} {}", x.is_subset(&y), x.is_disjoint(&y), (&x & &y).is_subset(&y));
    let mut z = x.clone();
    println!("{} {} {:?}", z.insert(4), z.insert(5), z.range(2..6).collect::<Vec<_>>());
    z.retain(|v| v % 3 != 0);
    let top = z.split_off(&6);
    println!("{:?} {:?}", z, top);
    println!("{:?} {:?}", z.pop_first(), z.iter().rev().next());
    let mut letters: BTreeSet<char> = "hello world".chars().filter(|c| c.is_alphabetic()).collect();
    println!("{:?} {}", letters, letters.contains(&'w'));
    letters.remove(&'l');
    let s: String = letters.into_iter().collect();
    println!("{}", s);
}
