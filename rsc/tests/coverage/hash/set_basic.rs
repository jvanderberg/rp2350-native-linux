//@ rank: 1
//@ item: HashSet insert, contains, len, dedup through a set
//@ src: std
use std::collections::HashSet;
fn main() {
    let mut s = HashSet::new();
    println!("{} {}", s.insert(3), s.insert(3));
    s.insert(5);
    println!("{} {} {}", s.contains(&3), s.contains(&4), s.len());
    let v = vec![1, 2, 2, 3, 3, 3];
    let uniq: HashSet<i32> = v.into_iter().collect();
    let mut u: Vec<_> = uniq.into_iter().collect();
    u.sort();
    println!("{:?} {}", u, s.remove(&5));
}
