//@ milestone: M6
//@ expect: accept
// The borrow-heavy core of P's wordfreq port (rsc6/ports
// tests/ports/wordfreq.rs): `*m.entry(k).or_insert(0) += 1` in a loop,
// a `Vec<(&str, usize)>` borrowed out of the map and returned, sorted by
// a closure (`then_with` spelled as a match), then the map consumed by `into_iter`. (Words come from a
// fixed list instead of stdin.)

use std::collections::HashMap;

fn top_n(counts: &HashMap<String, usize>, n: usize) -> Vec<(&str, usize)> {
    let mut v: Vec<(&str, usize)> = counts.iter().map(|(k, v)| (k.as_str(), *v)).collect();
    v.sort_by(|a, b| match b.1.cmp(&a.1) {
        std::cmp::Ordering::Equal => a.0.cmp(b.0),
        o => o,
    });
    v.truncate(n);
    v
}

fn bump<'m>(counts: &'m mut HashMap<String, usize>, w: &str) -> &'m mut usize {
    let c = counts.entry(w.to_string()).or_insert(0);
    *c += 1;
    c
}

fn main() {
    let words = ["the", "cat", "the", "hat", "a", "cat", "the"];
    let mut counts: HashMap<String, usize> = HashMap::new();
    let mut lengths: HashMap<usize, usize> = HashMap::new();
    let mut total = 0;
    for word in words {
        *lengths.entry(word.len()).or_insert(0) += 1;
        *counts.entry(word.to_string()).or_insert(0) += 1;
        total += 1;
    }
    *bump(&mut counts, "hat") += 10;
    if let Some(c) = counts.get_mut("cat") {
        *c *= 2;
    }
    println!("{} words, {} distinct", total, counts.len());
    let top = top_n(&counts, 2);
    for (rank, (word, count)) in top.iter().enumerate() {
        println!("{}. {} {}", rank + 1, word, count);
    }
    drop(top);
    counts.clear();
    let mut lens: Vec<(usize, usize)> = lengths.into_iter().collect();
    lens.sort();
    for (len, c) in &lens {
        println!("{} {}", len, c);
    }
}
