//@ milestone: M6
// Compiler-known `From<[T; N]>` for Vec, HashMap and HashSet: from_iter
// over the array's by-value IntoIterator (G3a's), through `T::from`,
// `.into()` and a generic `From` bound.
use std::collections::{HashMap, HashSet};

fn make<T: From<[u8; 2]>>() -> T {
    T::from([7, 8])
}

fn main() {
    let v: Vec<u8> = Vec::from([1, 2]);
    let w = Vec::from([String::from("a"), String::from("bc")]);
    println!("{:?} {:?}", v, w);
    let m = HashMap::from([(1, "one"), (2, "two"), (3, "three")]);
    let mut keys: Vec<_> = m.keys().copied().collect();
    keys.sort();
    println!("{:?} {} {}", keys, m[&2], m.len());
    let s: HashSet<char> = ['x', 'y', 'x'].into();
    println!("{} {} {}", s.len(), s.contains(&'x'), s.contains(&'z'));
    let e: Vec<u64> = Vec::from([]);
    println!("{:?}", e);
    let g: Vec<u8> = make();
    println!("{:?}", g);
    let n: Vec<i64> = [5, 6].into();
    println!("{:?}", n);
}
