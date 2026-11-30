//@ milestone: M6
//@ std-lite: oracle-only
// G78: HashSet union, intersection, difference, symmetric_difference
// (and `|`, `&`, `^`, `-`), retain and drain; HashMap retain and drain
// (a Drain dropped part-way, a forgotten one). The iteration order is the
// table's, so every listing is sorted first.
use std::collections::{HashMap, HashSet};

#[derive(Debug)]
struct Noisy(u32);

impl Drop for Noisy {
    fn drop(&mut self) {
        // (no number: the drops come in table order)
        print!("d ");
    }
}

fn sorted<'a, I: Iterator<Item = &'a u32>>(it: I) -> Vec<u32> {
    let mut v: Vec<u32> = it.copied().collect();
    v.sort();
    v
}

fn sorted_set(s: &HashSet<u32>) -> Vec<u32> {
    sorted(s.iter())
}

fn main() {
    let a: HashSet<u32> = [1, 2, 3, 4, 5].iter().copied().collect();
    let b: HashSet<u32> = [4, 5, 6, 7].iter().copied().collect();
    println!("{:?}", sorted(a.union(&b)));
    println!("{:?}", sorted(a.intersection(&b)));
    println!("{:?} {:?}", sorted(a.difference(&b)), sorted(b.difference(&a)));
    println!("{:?}", sorted(a.symmetric_difference(&b)));
    println!("{} {} {}", a.union(&b).count(), a.intersection(&b).count(), b.symmetric_difference(&a).count());
    println!("{:?} {:?}", sorted_set(&(&a | &b)), sorted_set(&(&a & &b)));
    println!("{:?} {:?}", sorted_set(&(&a ^ &b)), sorted_set(&(&a - &b)));
    // one-element results print the same whatever the order
    let one: HashSet<u32> = [5].iter().copied().collect();
    println!("{:?} {:?}", one.intersection(&a), one.difference(&b));
    let total: u32 = a.union(&b).sum();
    let hit = a.intersection(&b).any(|&x| x == 5);
    println!("{} {}", total, hit);
    // retain and drain on a set
    let mut c: HashSet<u32> = (0..20).collect();
    c.retain(|&x| x % 3 == 0);
    println!("{:?} {}", sorted_set(&c), c.len());
    let mut drained: Vec<u32> = c.drain().collect();
    drained.sort();
    println!("{:?} {} {}", drained, c.len(), c.is_empty());
    c.insert(9);
    println!("{:?}", sorted_set(&c));
    // retain on a map: the values as `f` left them, the rejected dropped
    let mut m: HashMap<u32, Noisy> = HashMap::new();
    for k in 0..6 {
        m.insert(k, Noisy(k * 10));
    }
    let mut calls = 0;
    m.retain(|k, v| {
        calls += 1;
        v.0 += 1;
        k % 2 == 0
    });
    println!();
    let mut kept: Vec<(u32, u32)> = m.iter().map(|(k, v)| (*k, v.0)).collect();
    kept.sort();
    println!("{} {:?}", calls, kept);
    // drain: all of it, then part of it (the rest dropped with the Drain)
    let mut got: Vec<u32> = m.drain().map(|(k, v)| k + v.0).collect();
    got.sort();
    println!();
    println!("{:?} {}", got, m.len());
    for k in 0..4 {
        m.insert(k, Noisy(k));
    }
    {
        let mut d = m.drain();
        let first = d.next().map(|(k, v)| k == v.0);
        println!("{:?} {}", first, d.len());
    }
    println!();
    println!("{} {}", m.len(), m.is_empty());
    m.insert(7, Noisy(70));
    std::mem::forget(m.drain());
    println!("{} {:?}", m.len(), m.get(&7).map(|v| v.0));
    m.insert(8, Noisy(80));
    println!("{:?}", m.get(&8).map(|v| v.0));
}
