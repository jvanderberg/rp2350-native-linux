//@ milestone: M6
//@ std-lite: oracle-only
// What std-lite has back now that G1, G11, G15, G16, G19, G20 and G26
// are fixed (FilterMap's DoubleEnded, `for` over an adapter):
// `&mut I` is an Iterator and `by_ref` returns `&mut Self` (G11),
// `&mut H` is a Hasher (G11), FromIterator and Extend take any
// IntoIterator (G1), RefCell's clone through `.clone()` on a Ref (G15),
// Rc::make_mut's raw write (G16), and `+=` with a reference (G20).
use std::cell::RefCell;
use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::iter::FromIterator;
use std::rc::Rc;

fn total<I: Iterator<Item = i32>>(it: I) -> i32 {
    let mut n = 0;
    for x in it {
        n += x;
    }
    n
}

fn hash_into<H: Hasher>(mut h: H, v: u32) {
    v.hash(&mut h);
    h.write_u8(7);
}

struct Last {
    left: u32,
}

impl Iterator for Last {
    type Item = u32;
    fn next(&mut self) -> Option<u32> {
        if self.left == 0 {
            None
        } else {
            self.left -= 1;
            Some(self.left)
        }
    }
}

impl Last {
    fn last(&self) -> u32 {
        self.left + 100
    }
}

fn main() {
    let v = vec![1, 2, 3, 4, 5, 6];
    let mut it = v.iter().copied();
    let first: Vec<i32> = it.by_ref().take(2).collect();
    println!("{:?} then {:?}", first, it.size_hint());
    println!("{}", total(&mut it));
    println!("{:?}", it.next());
    let mut r = v.iter();
    let mut seen = 0;
    for x in &mut r {
        seen += x;
        if *x == 3 {
            break;
        }
    }
    println!("{} {:?} {:?}", seen, r.next_back(), (&mut r).len());
    let mut w = 0;
    for y in v.iter().take(3).rev() {
        w = w * 10 + *y;
    }
    let mut odd: Vec<i32> = v.iter().filter_map(|x| if *x % 2 == 1 { Some(*x * 10) } else { None }).rev().collect();
    odd.push(w);
    println!("{:?}", odd);
    let mut l = Last { left: 3 };
    let m = &mut l;
    println!("{:?} {:?}", m.next(), m.last());

    let mut a = DefaultHasher::new();
    let mut b = DefaultHasher::new();
    hash_into(&mut a, 42);
    42u32.hash(&mut b);
    b.write_u8(7);
    println!("{}", a.finish() == b.finish());

    let w = Vec::from_iter(vec![3, 1, 2]);
    let mut x: Vec<i32> = Vec::new();
    x.extend(vec![9, 8]);
    x.extend(w.iter().map(|n| n * 10));
    println!("{:?} {:?}", w, x);
    let s = String::from_iter(vec!['h', 'i']);
    let mut t = String::new();
    t.extend(vec!["a", "b"]);
    t.extend(vec![String::from("c")]);
    println!("{} {}", s, t);
    let mut m: HashMap<&str, i32> = HashMap::from_iter(vec![("a", 1), ("b", 2)]);
    m.extend(vec![("c", 3)]);
    let mut keys: Vec<&&str> = m.keys().collect();
    keys.sort();
    println!("{:?}", keys);
    let mut hs: HashSet<i32> = HashSet::from_iter(vec![1, 2, 2]);
    hs.extend(vec![3, 1]);
    let mut hv: Vec<i32> = hs.into_iter().collect();
    hv.sort();
    println!("{:?}", hv);

    let c = RefCell::new(vec![1, 2]);
    let d = c.clone();
    c.borrow_mut().push(3);
    println!("{:?} {:?}", c, d);
    let mut p = Rc::new(5);
    let weak = Rc::downgrade(&p);
    *Rc::make_mut(&mut p) += 1;
    println!("{} {:?}", p, weak.upgrade());

    let mut n = 0;
    let k: &i32 = &4;
    n += k;
    for y in v.iter() {
        n += y;
    }
    let mut f = 1.5f64;
    f += &0.25;
    println!("{} {}", n, f);
}
