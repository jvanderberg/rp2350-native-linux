//@ milestone: M6
//@ std-lite: oracle-only
// The adapters without closures, over slices, Vec and ranges (the
// std::ops::Range struct written out until `a..b` builds one): count,
// last, nth, enumerate, zip, skip, take, step_by, chain, rev, peekable,
// sum, product, min, max, collect, copied, cloned.

use std::ops::Range;

fn show<I: Iterator>(mut it: I) where I::Item: std::fmt::Debug {
    loop {
        match it.next() {
            Some(x) => print!("{:?} ", x),
            None => break,
        }
    }
    println!();
}

fn main() {
    let v = vec![3, 1, 4, 1, 5, 9, 2, 6];
    println!("{} {:?} {:?}", v.iter().count(), v.iter().last(), v.iter().nth(2));
    show(v.iter().enumerate());
    show(v.iter().zip(v.iter().skip(1)));
    show(v.iter().skip(5));
    show(v.iter().take(3));
    show(v.iter().step_by(3));
    show(v.iter().take(2).chain(v.iter().skip(6)));
    show(v.iter().rev());
    show(v.iter().enumerate().rev());
    show(v.iter().skip(2).take(4).rev());
    show(v.iter().rev().step_by(2));
    show(v.iter().copied().skip(1).step_by(3));
    let s: i32 = v.iter().sum();
    let p: i64 = v.iter().map_free();
    println!("sum {} product {}", s, p);
    println!("min {:?} max {:?}", v.iter().min(), v.iter().max());
    let e: Vec<i32> = Vec::new();
    println!("{:?} {:?} {}", e.iter().max(), e.iter().last(), e.iter().sum::<i32>());

    let mut pk = v.iter().peekable();
    println!("{:?} {:?} {:?}", pk.peek().copied(), pk.next(), pk.peek().copied());
    if let Some(x) = pk.peek_mut() {
        println!("peeked {}", x);
    }
    println!("{:?} {:?}", pk.nth(2), pk.size_hint());

    // (rev before copied: Copied has no DoubleEndedIterator in rsc yet, G10)
    let doubled: Vec<i32> = v.iter().rev().copied().collect();
    println!("{:?} {}", doubled, doubled.capacity());
    let c: Vec<&i32> = v.iter().skip(3).collect();
    println!("{:?}", c);
    let words = vec![String::from("ab"), String::from("cd")];
    let cl: Vec<String> = words.iter().cloned().collect();
    println!("{:?}", cl);
    let chars = ['h', 'é', 'y'];
    let st: String = chars.iter().collect();
    println!("{} {}", st, st.len());
    // (the IntoIter's type written out until rsc normalizes `into_iter()`'s
    // projection, gap G2)
    let wi: std::vec::IntoIter<String> = words.into_iter();
    let joined: String = wi.collect();
    println!("{}", joined);

    // ranges as values
    let r = Range { start: 2, end: 7 };
    println!("{:?} {} {} {:?}", r, r.contains(&4), r.is_empty(), r.size_hint());
    show(Range { start: 0u8, end: 5 }.rev());
    show(Range { start: -3i64, end: 3 }.step_by(2));
    let t: u32 = Range { start: 1u32, end: 11 }.sum();
    let f: u64 = Range { start: 1u64, end: 11 }.product();
    println!("{} {} {}", t, f, Range { start: 0usize, end: 100 }.count());
    let mut r = Range { start: 0, end: 10 };
    println!("{:?} {:?} {:?} {:?}", r.nth(3), r.next_back(), r.nth_back(2), r);
    let mut by = Range { start: 0, end: 6 };
    show(by.by_ref().take(2));
    show(by);
    let fl = vec![0.5f64, 1.25, 2.0];
    println!("{} {}", fl.iter().sum::<f64>(), fl.iter().product::<f64>());
}

trait MapFree {
    fn map_free(self) -> i64;
}

/// The product as an i64, without `map`.
impl<'a, I: Iterator<Item = &'a i32>> MapFree for I {
    fn map_free(self) -> i64 {
        let mut p = 1i64;
        let mut it = self;
        loop {
            match it.next() {
                Some(x) => p *= *x as i64,
                None => return p,
            }
        }
    }
}
