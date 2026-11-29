//@ milestone: M6
// WORKAROUND COPY of tests/ports/wordfreq.rs, edited only to get past these
// rsc gaps (rsc/tests/ports/STATUS.md): S37 = 3.7 str, P9 = G42.
// Remove it when tests/ports/wordfreq.rs passes as written.
// wordfreq: the N most common words on stdin, case-folded, with ties broken
// alphabetically; then a histogram of word lengths.
//@ run-args: 12
use std::collections::HashMap;
use std::env;
use std::io::{self, BufRead};

fn normalize(word: &str) -> Option<String> {
    let w: String = word
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == '\'')
        .map(|c| c.to_ascii_lowercase())
        .collect();
    let w = w.trim_matches('\'').to_string();
    if w.is_empty() {
        None
    } else {
        Some(w)
    }
}

fn top_n(counts: &HashMap<String, usize>, n: usize) -> Vec<(&str, usize)> {
    let mut v: Vec<(&str, usize)> = counts.iter().map(|(k, v)| (k.as_str(), *v)).collect();
    v.sort_by(|a, b| match b.1.cmp(&a.1) { std::cmp::Ordering::Equal => a.0.cmp(b.0), o => o });
    v.truncate(n);
    v
}

fn main() {
    let n: usize = env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(10);

    let stdin = io::stdin();
    let mut counts: HashMap<String, usize> = HashMap::new();
    let mut lengths: HashMap<usize, usize> = HashMap::new();
    let mut total = 0;
    for line in stdin.lock().lines() {
        let line = line.expect("read error");
        for word in line.split_whitespace().filter_map(normalize) {
            *lengths.entry(word.len()).or_insert(0) += 1;
            *counts.entry(word).or_default() += 1;
            total += 1;
        }
    }

    println!("{} words, {} distinct", total, counts.len());
    let top = top_n(&counts, n);
    let width = top.iter().map(|(w, _)| w.len()).max().unwrap_or(0);
    for (rank, (word, count)) in top.iter().enumerate() {
        let pct = *count as f64 * 100.0 / total as f64;
        println!("{:>3}. {:<width$} {:>4} {:>5.1}%", rank + 1, word, count, pct, width = width);
    }

    println!();
    let mut lens: Vec<_> = lengths.into_iter().collect();
    lens.sort();
    let max = lens.iter().map(|&(_, c)| c).max().unwrap_or(1);
    for (len, c) in &lens {
        let bar = "#".repeat((c * 40 + max - 1) / max);
        println!("{:>2} {:>4} {}", len, c, bar);
    }
}
