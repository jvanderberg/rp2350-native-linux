//@ rank: 2
//@ item: union, intersection, difference, symmetric_difference
//@ src: std
use std::collections::HashSet;
fn sorted(s: impl Iterator<Item = i32>) -> Vec<i32> {
    let mut v: Vec<i32> = s.collect();
    v.sort();
    v
}
fn main() {
    let a: HashSet<i32> = [1, 2, 3, 4].into_iter().collect();
    let b: HashSet<i32> = [3, 4, 5].into_iter().collect();
    println!("{:?}", sorted(a.union(&b).copied()));
    println!("{:?}", sorted(a.intersection(&b).copied()));
    println!("{:?}", sorted(a.difference(&b).copied()));
    println!("{:?}", sorted(a.symmetric_difference(&b).copied()));
    println!("{} {}", a.is_subset(&b), a.is_disjoint(&b));
}
