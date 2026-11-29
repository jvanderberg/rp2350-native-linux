//@ milestone: M6
//@ std-lite: oracle-only
// The closure methods outside Iterator: sort_by and sort_by_key (each
// comparison printed: rustc's order, up to 20 elements), retain (and its
// drops), Option's map, and_then, unwrap_or_else, ok_or_else, Result's
// map and map_err, and HashMap's or_insert_with and and_modify.

use std::cmp::Ordering;
use std::collections::HashMap;

struct Loud(i32);

impl Drop for Loud {
    fn drop(&mut self) {
        print!("drop{} ", self.0);
    }
}

fn main() {
    let mut v = vec![5, 2, 8, 2, 9, 1];
    v.sort_by(|a, b| {
        print!("{}?{} ", a, b);
        b.cmp(a)
    });
    println!("\nsort_by {:?}", v);
    let mut p = vec![(3, 'a'), (1, 'b'), (3, 'c'), (2, 'd'), (1, 'e')];
    p.sort_by_key(|x| {
        print!("k{} ", x.1);
        x.0
    });
    println!("\nsort_by_key {:?}", p);
    p.sort_by(|a, b| a.1.cmp(&b.1).reverse());
    println!("by name, reversed {:?}", p);
    let mut words = vec!["pear", "fig", "banana", "kiwi"];
    words.sort_by(|a, b| match a.len().cmp(&b.len()) {
        Ordering::Equal => a.cmp(b),
        o => o,
    });
    println!("{:?}", words);
    let mut e: Vec<i32> = Vec::new();
    e.sort_by_key(|x| *x);
    let mut z = vec![(), (), ()];
    z.sort_by(|_, _| {
        print!("never ");
        Ordering::Less
    });
    println!("{:?} {}", e, z.len());

    let mut r = vec![1, 2, 3, 4, 5, 6, 7];
    r.retain(|x| {
        print!("r{} ", x);
        x % 3 != 0
    });
    println!("\nretain {:?} {}", r, r.len());
    let mut l = vec![Loud(1), Loud(2), Loud(3), Loud(4)];
    l.retain(|x| {
        print!("ask{} ", x.0);
        x.0 % 2 == 0
    });
    println!("\nkept {}", l.len());
    drop(l);
    println!();

    let some: Option<i32> = Some(4);
    let none: Option<i32> = None;
    println!("{:?} {:?}", some.map(|x| x * 3), none.map(|x| x * 3));
    println!("{:?} {:?} {:?}", some.and_then(|x| if x > 3 { Some(x - 3) } else { None }), some.and_then(|x| if x > 9 { Some(x) } else { None }), none.and_then(|x| Some(x)));
    println!("{} {}", some.unwrap_or_else(|| {
        print!("not called ");
        0
    }), none.unwrap_or_else(|| {
        print!("called ");
        -1
    }));
    println!("{:?} {:?}", some.ok_or_else(|| "missing"), none.ok_or_else(|| "missing"));
    let ok: Result<i32, String> = Ok(7);
    let err: Result<i32, String> = Err(String::from("bad input"));
    println!("{:?} {:?}", ok.clone().map(|x| x + 1), err.clone().map(|x| x + 1));
    println!("{:?} {:?}", ok.map_err(|e| e.len()), err.map_err(|e| e.len()));

    let mut counts: HashMap<&str, i32> = HashMap::new();
    let text = vec!["a", "b", "a", "c", "b", "a"];
    let mut it = text.iter();
    while let Some(w) = it.next() {
        counts.entry(*w).and_modify(|c| *c += 1).or_insert_with(|| {
            print!("new {} ", w);
            1
        });
    }
    println!("\na={} b={} c={} len={}", counts["a"], counts["b"], counts["c"], counts.len());
    let mut lists: HashMap<i32, Vec<i32>> = HashMap::new();
    let mut n = 0;
    while n < 7 {
        lists.entry(n % 3).or_insert_with(Vec::new).push(n);
        n += 1;
    }
    println!("{:?} {:?} {:?}", lists[&0], lists[&1], lists.get(&2));
}
