//@ milestone: M5
//@ std-lite: oracle-only
// Slice methods over PartialEq and Ord (SliceEqExt, SliceOrdExt), by
// method syntax and through Vec's Deref: contains, starts_with,
// ends_with, sort (stable), sort_unstable, binary_search. Under rustc these
// reach core's own methods; std-tests/host/ext_check.rs checks std-lite's.
use std::cmp::Ordering;

#[derive(Debug)]
struct K(i32, char);
impl PartialEq for K {
    fn eq(&self, o: &K) -> bool {
        self.0 == o.0
    }
}
impl Eq for K {}
impl PartialOrd for K {
    fn partial_cmp(&self, o: &K) -> std::option::Option<Ordering> {
        Some(self.0.cmp(&o.0))
    }
}
impl Ord for K {
    fn cmp(&self, o: &K) -> Ordering {
        self.0.cmp(&o.0)
    }
}

fn main() {
    let v = vec![3, 1, 4, 1, 5, 9, 2, 6];
    println!("{} {} {}", v.contains(&4), v.contains(&7), v[2..].contains(&1));
    println!("{} {} {}", v.starts_with(&[3, 1]), v.starts_with(&[1]), v.starts_with(&[]));
    println!("{} {} {}", v.ends_with(&[2, 6]), v.ends_with(&v[..]), v[..3].ends_with(&[1, 4, 1]));
    let names = vec![String::from("bo"), String::from("al"), String::from("cy")];
    println!("{} {}", names.contains(&String::from("al")), names.contains(&String::from("zz")));
    let bytes: &[u8] = b"hello";
    println!("{} {}", bytes.starts_with(b"he"), bytes.ends_with(b"lo!"));

    let mut s = v.clone();
    s.sort();
    println!("{:?}", s);
    let mut e: Vec<i32> = Vec::new();
    e.sort();
    println!("{:?} {:?}", e, e.binary_search(&1));
    let mut n2 = names.clone();
    n2.sort_unstable();
    println!("{:?}", n2);
    let mut ks = vec![K(2, 'a'), K(1, 'b'), K(2, 'c'), K(0, 'd'), K(1, 'e')];
    ks.sort();
    println!("{:?}", ks);
    println!("{}{}{}{}{}", ks[0].1, ks[1].1, ks[2].1, ks[3].1, ks[4].1);

    let d = vec![1, 2, 2, 2, 3, 5, 8];
    println!("{:?} {:?} {:?}", d.binary_search(&3), d.binary_search(&2), d.binary_search(&4));
    println!("{:?} {:?}", d.binary_search(&0), d.binary_search(&9));
    println!("{:?}", n2.binary_search(&String::from("bo")));
}
