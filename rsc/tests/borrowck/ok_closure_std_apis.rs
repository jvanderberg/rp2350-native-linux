//@ milestone: M6
//@ expect: accept
// Closures passed to std's closure-taking methods (sort_by, sort_by_key,
// retain, Option/Result map and friends, Entry or_insert_with and
// and_modify), capturing locals by reference, by unique borrow and by
// move, with the captured values used again afterwards.

use std::collections::HashMap;

struct Rec { key: u32, name: String }

fn sorts(v: &mut Vec<Rec>, order: &[u32]) {
    v.sort_by_key(|r| r.key);
    let rank = |k: u32| order.iter().position(|o| *o == k).unwrap_or(99);
    v.sort_by(|a, b| rank(a.key).cmp(&rank(b.key)));
    let mut calls = 0;
    v.sort_by(|a, b| {
        calls += 1;
        a.name.cmp(&b.name)
    });
    v.push(Rec { key: calls, name: String::new() });
}

fn retains(v: &mut Vec<i32>, limit: i32) -> usize {
    let mut dropped = 0;
    v.retain(|x| {
        let keep = *x < limit;
        if !keep {
            dropped += 1;
        }
        keep
    });
    v.push(dropped);
    v.len()
}

fn options(o: Option<&String>, d: &String) -> usize {
    let n = o.map(|s| s.len()).unwrap_or(0);
    let r: &String = o.unwrap_or(d);
    let m = o.and_then(|s| if s.is_empty() { None } else { Some(s.len()) }).unwrap_or_else(|| d.len());
    let mut seen = 0;
    if let Some(s) = o.and_then(|s| if s.len() > 1 { Some(s) } else { None }) {
        seen += s.len();
    }
    n + m + r.len() + seen
}

fn results(r: Result<i32, String>, log: &mut Vec<String>) -> i32 {
    let v = r.map(|x| x * 2).map_err(|e| {
        log.push(e.clone());
        e.len()
    });
    log.push(String::from("done"));
    match v {
        Ok(x) => x,
        Err(n) => n as i32,
    }
}

fn entries(words: &[String]) -> HashMap<String, usize> {
    let mut m: HashMap<String, usize> = HashMap::new();
    let mut created = 0;
    for w in words {
        *m.entry(w.clone()).or_insert_with(|| {
            created += 1;
            0
        }) += 1;
        m.entry(w.clone()).and_modify(|c| *c += 1).or_insert(1);
    }
    m.insert(String::from("created"), created);
    m
}

fn apply<F: FnMut(i32)>(n: i32, mut f: F) {
    for i in 0..n {
        f(i);
    }
}

fn call_twice<F: Fn() -> usize>(f: F) -> usize {
    f() + f()
}

fn consume<F: FnOnce() -> String>(f: F) -> String {
    f()
}

fn generic_closures(v: &mut Vec<i32>, s: String) -> usize {
    let mut total = 0;
    apply(3, |i| total += i);
    apply(2, |i| v.push(i));
    let n = call_twice(|| v.len());
    let t = consume(move || s + "!");
    v.push(total);
    n + t.len()
}

fn main() {
    let mut v = vec![Rec { key: 2, name: String::from("b") }, Rec { key: 1, name: String::from("a") }];
    sorts(&mut v, &[1, 2]);
    let mut w = vec![1, 5, 2];
    println!("{}", retains(&mut w, 3));
    let s = String::from("xy");
    let d = String::new();
    println!("{}", options(Some(&s), &d));
    let mut log = Vec::new();
    println!("{}", results(Err(String::from("e")), &mut log));
    println!("{}", entries(&[s.clone(), s.clone()]).len());
    println!("{}", generic_closures(&mut w, s));
    println!("{} {}", v.len(), log.len());
}
