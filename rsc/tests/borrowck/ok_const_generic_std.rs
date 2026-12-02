//@ milestone: M6
//@ expect: accept
// std's const-generic impls (plan 3.9, G3) with borrows around them:
// `HashMap::from` / `Vec::from` / `HashSet::from` of
// arrays holding borrows of a local still used after, `Vec::from` of an
// array clone, `concat`/`join` of an array, a `Vec<[i32; 2]>` sorted then
// an element borrowed mutably.
use std::collections::{HashMap, HashSet};

fn main() {
    let k = String::from("a");
    let m = HashMap::from([(k.as_str(), 1), ("b", 2)]);
    let v = Vec::from([&k, &k]);
    println!("{} {} {}", m.len(), v.len(), k);

    let a = [String::from("x")];
    let w: Vec<String> = Vec::from(a.clone());
    println!("{} {}", w.len(), a.len());

    let parts = [vec![1, 2], vec![3]];
    let flat = parts.concat();
    let ws = [String::from("a"), String::from("b")];
    let s = ws.concat();
    let j = ws.join("-");
    println!("{:?} {} {} {:?}", flat, s, j, parts);

    let x = 5;
    let hs = HashSet::from([&x, &x]);
    println!("{}", hs.len());

    let mut pts: Vec<[i32; 2]> = vec![[1, 2], [0, 5]];
    pts.sort();
    let first = &mut pts[0];
    first[1] += 1;
    let mx = pts.iter().map(|p| p[0] + p[1]).max();
    pts.dedup();
    println!("{:?} {:?}", mx, pts);

    let words = [String::from("b"), String::from("a")];
    let mut v2 = Vec::from(words);
    v2.sort();
    let joined = [v2[0].as_str(), v2[1].as_str()].concat();
    v2.push(joined);
    println!("{:?}", v2);
}
