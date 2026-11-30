//@ rank: 2
//@ item: a manual impl Ord + PartialOrd, used by sort
//@ src: std
use std::cmp::Ordering;
#[derive(Debug, PartialEq, Eq)]
struct Task { pri: u32, name: String }
impl Ord for Task {
    fn cmp(&self, other: &Self) -> Ordering {
        other.pri.cmp(&self.pri).then_with(|| self.name.cmp(&other.name))
    }
}
impl PartialOrd for Task {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> { Some(self.cmp(other)) }
}
fn main() {
    let mut v = vec![Task { pri: 1, name: "b".into() }, Task { pri: 5, name: "a".into() }, Task { pri: 1, name: "a".into() }];
    v.sort();
    for t in &v { print!("{}{} ", t.pri, t.name); }
    println!("{}", v[0] < v[1]);
}
