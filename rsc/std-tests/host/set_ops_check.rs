// Host-only: G78's HashSet union, intersection, difference and
// symmetric_difference (and `|`, `&`, `^`, `-`), HashMap and HashSet
// retain and drain (std/collections.rs) against std's, on random pairs of
// sets. The elements compare and hash by key only and carry a tag naming
// their set, so each operation must take its elements from the set std's
// does (the iteration order itself is std-lite's own: the contents are
// compared sorted). retain must drop a rejected entry before its next
// call, as hashbrown does; drain must yield or drop every entry once and
// leave the map empty and usable. Built and run by ../run.sh.
use std::cell::RefCell;
use std::collections::{HashMap as CMap, HashSet as CSet};
use stdlite::collections::{HashMap as SMap, HashSet as SSet};
use stdlite::hash::{Hash as SHash, Hasher as SHasher};
use stdlite::iter::{ExactSizeIterator as SEx, Iterator as SIt};
use stdlite::option::Option as SOption;

fn o<T>(x: SOption<T>) -> Option<T> {
    match x {
        SOption::Some(v) => Some(v),
        SOption::None => None,
    }
}

fn so(x: SOption<usize>) -> Option<usize> {
    o(x)
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        self.0 ^ (self.0 >> 29)
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

/// Equal and hashed by `k` alone; `tag` says which set it's from.
#[derive(Clone, Copy, Debug)]
struct E {
    k: u32,
    tag: u8,
}
impl PartialEq for E {
    fn eq(&self, other: &E) -> bool {
        self.k == other.k
    }
}
impl Eq for E {}
impl std::hash::Hash for E {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        std::hash::Hash::hash(&self.k, h)
    }
}
impl SHash for E {
    fn hash<H: SHasher>(&self, h: &mut H) {
        SHash::hash(&self.k, h)
    }
}

/// An iterator's items as (k, tag), in order, with its first size_hint.
fn lite_items<'a, I: SIt<Item = &'a E>>(mut it: I) -> ((usize, Option<usize>), Vec<(u32, u8)>) {
    let (l, h) = it.size_hint();
    let mut v = Vec::new();
    while let SOption::Some(e) = it.next() {
        v.push((e.k, e.tag));
    }
    let (l2, h2) = it.size_hint();
    assert_eq!((l2, so(h2)), (0, Some(0)), "exhausted size_hint");
    ((l, so(h)), v)
}

fn core_items<'a, I: Iterator<Item = &'a E>>(it: I) -> ((usize, Option<usize>), Vec<(u32, u8)>) {
    let hint = it.size_hint();
    (hint, it.map(|e| (e.k, e.tag)).collect())
}

/// The same items, the same tags in the same pattern (which set comes
/// first), the same first size_hint.
fn same(what: &str, a: ((usize, Option<usize>), Vec<(u32, u8)>), b: ((usize, Option<usize>), Vec<(u32, u8)>)) {
    assert_eq!(a.0, b.0, "{} size_hint", what);
    let ta: Vec<u8> = a.1.iter().map(|x| x.1).collect();
    let tb: Vec<u8> = b.1.iter().map(|x| x.1).collect();
    assert_eq!(ta, tb, "{} tags", what);
    let (mut x, mut y) = (a.1, b.1);
    x.sort();
    y.sort();
    assert_eq!(x, y, "{} items", what);
}

fn sorted_set(s: &SSet<E>) -> Vec<(u32, u8)> {
    let mut v = Vec::new();
    let mut it = s.iter();
    while let SOption::Some(e) = it.next() {
        v.push((e.k, e.tag));
    }
    v.sort();
    v
}

fn sorted_cset(s: &CSet<E>) -> Vec<(u32, u8)> {
    let mut v: Vec<(u32, u8)> = s.iter().map(|e| (e.k, e.tag)).collect();
    v.sort();
    v
}

fn set_ops(r: &mut Rng) -> usize {
    let range = 1 + r.below(40) as u32;
    let (na, nb) = (r.below(30), r.below(30));
    let mut sa: SSet<E> = SSet::new();
    let mut sb: SSet<E> = SSet::new();
    let mut ca: CSet<E> = CSet::new();
    let mut cb: CSet<E> = CSet::new();
    for _ in 0..na {
        let e = E { k: r.below(range as u64) as u32, tag: 1 };
        sa.insert(e);
        ca.insert(e);
    }
    for _ in 0..nb {
        let e = E { k: r.below(range as u64) as u32, tag: 2 };
        sb.insert(e);
        cb.insert(e);
    }
    // equal sizes now and then (the tie rules)
    if r.below(4) == 0 {
        while sb.len() > sa.len() {
            let k = o(sb.iter().next()).unwrap().k;
            sb.remove(&E { k, tag: 0 });
            cb.remove(&E { k, tag: 0 });
        }
        while sa.len() > sb.len() {
            let k = o(sa.iter().next()).unwrap().k;
            sa.remove(&E { k, tag: 0 });
            ca.remove(&E { k, tag: 0 });
        }
    }
    let mut n = 0;
    for (x, y, cx, cy) in [(&sa, &sb, &ca, &cb), (&sb, &sa, &cb, &ca)] {
        same("union", lite_items(x.union(y)), core_items(cx.union(cy)));
        same("intersection", lite_items(x.intersection(y)), core_items(cx.intersection(cy)));
        same("difference", lite_items(x.difference(y)), core_items(cx.difference(cy)));
        same("symmetric_difference", lite_items(x.symmetric_difference(y)), core_items(cx.symmetric_difference(cy)));
        assert_eq!(sorted_set(&(x | y)), sorted_cset(&(cx | cy)), "|");
        assert_eq!(sorted_set(&(x & y)), sorted_cset(&(cx & cy)), "&");
        assert_eq!(sorted_set(&(x ^ y)), sorted_cset(&(cx ^ cy)), "^");
        assert_eq!(sorted_set(&(x - y)), sorted_cset(&(cx - cy)), "-");
        // a clone part-way yields the same rest; Debug lists the items
        let mut u = x.union(y);
        let _ = u.next();
        let rest = lite_items(u.clone()).1;
        assert_eq!(lite_items(u).1, rest);
        let items: Vec<E> = lite_items(x.symmetric_difference(y)).1.iter().map(|&(k, tag)| E { k, tag }).collect();
        assert_eq!(format!("{:?}", x.symmetric_difference(y)), format!("{:?}", items));
        let items: Vec<E> = lite_items(x.intersection(y)).1.iter().map(|&(k, tag)| E { k, tag }).collect();
        assert_eq!(format!("{:?}", x.intersection(y)), format!("{:?}", items));
        let items: Vec<E> = lite_items(x.difference(y)).1.iter().map(|&(k, tag)| E { k, tag }).collect();
        assert_eq!(format!("{:?}", x.difference(y)), format!("{:?}", items));
        let items: Vec<E> = lite_items(x.union(y)).1.iter().map(|&(k, tag)| E { k, tag }).collect();
        assert_eq!(format!("{:?}", x.union(y)), format!("{:?}", items));
        n += 12;
    }
    n
}

/// Logs its drop.
struct D<'a>(u32, u32, &'a RefCell<Vec<String>>);
impl Drop for D<'_> {
    fn drop(&mut self) {
        self.2.borrow_mut().push(format!("drop {}", self.0));
    }
}

/// Every rejecting call is followed at once by its entry's drop.
fn check_retain_log(log: &[String], what: &str) -> Vec<String> {
    let mut calls = Vec::new();
    let mut i = 0;
    while i < log.len() {
        let l = &log[i];
        if let Some(k) = l.strip_prefix("reject ") {
            assert_eq!(log.get(i + 1).map(|s| s.as_str()), Some(format!("drop {}", k).as_str()), "{} drop after reject: {:?}", what, log);
            calls.push(l.clone());
            i += 2;
        } else {
            assert!(l.starts_with("keep "), "{} stray {:?}", what, log);
            calls.push(l.clone());
            i += 1;
        }
    }
    calls.sort();
    calls
}

fn lite_map(m: &SMap<u32, D>) -> Vec<(u32, u32)> {
    let mut v = Vec::new();
    let mut it = m.iter();
    while let SOption::Some((k, d)) = it.next() {
        assert_eq!(*k, d.0);
        v.push((*k, d.1));
    }
    v.sort();
    v
}

fn core_map(m: &CMap<u32, D>) -> Vec<(u32, u32)> {
    let mut v: Vec<(u32, u32)> = m.iter().map(|(k, d)| (*k, d.1)).collect();
    v.sort();
    v
}

/// Random operations on both, compared (after a retain or drain, the
/// table must still work).
fn churn<'a>(r: &mut Rng, s: &mut SMap<u32, D<'a>>, c: &mut CMap<u32, D<'a>>, ls: &'a RefCell<Vec<String>>, lc: &'a RefCell<Vec<String>>, range: u64) {
    for _ in 0..60 {
        let k = r.below(range) as u32;
        let v = r.below(100) as u32;
        match r.below(4) {
            0 | 1 => {
                let a = o(s.insert(k, D(k, v, ls))).map(|d| d.1);
                let b = c.insert(k, D(k, v, lc)).map(|d| d.1);
                assert_eq!(a, b);
            }
            2 => assert_eq!(o(s.remove(&k)).map(|d| d.1), c.remove(&k).map(|d| d.1)),
            _ => assert_eq!(o(s.get(&k)).map(|d| d.1), c.get(&k).map(|d| d.1)),
        }
    }
    assert_eq!(s.len(), c.len());
    assert_eq!(lite_map(s), core_map(c));
}

fn maps(r: &mut Rng) -> usize {
    let ls = RefCell::new(Vec::new());
    let lc = RefCell::new(Vec::new());
    let range = 1 + r.below(60);
    let mut s: SMap<u32, D> = SMap::new();
    let mut c: CMap<u32, D> = CMap::new();
    churn(r, &mut s, &mut c, &ls, &lc, range);
    // retain: each call once, the rejected dropped at once, the values
    // as `f` left them
    let m = 1 + r.below(4) as u32;
    ls.borrow_mut().clear();
    lc.borrow_mut().clear();
    s.retain(|k, d| {
        d.1 += 1;
        let keep = (k + d.1) % m != 0;
        ls.borrow_mut().push(format!("{} {}", if keep { "keep" } else { "reject" }, k));
        keep
    });
    c.retain(|k, d| {
        d.1 += 1;
        let keep = (k + d.1) % m != 0;
        lc.borrow_mut().push(format!("{} {}", if keep { "keep" } else { "reject" }, k));
        keep
    });
    assert_eq!(check_retain_log(&ls.borrow(), "lite"), check_retain_log(&lc.borrow(), "std"));
    assert_eq!(s.len(), c.len());
    assert_eq!(lite_map(&s), core_map(&c));
    churn(r, &mut s, &mut c, &ls, &lc, range);
    // drain: `take` items, the rest dropped with it, the map empty after
    let take = r.below(8) as usize;
    let before = lite_map(&s);
    ls.borrow_mut().clear();
    lc.borrow_mut().clear();
    let (mut got_s, mut got_c) = (Vec::new(), Vec::new());
    {
        let mut d = s.drain();
        assert_eq!(SEx::len(&d), before.len());
        for _ in 0..take {
            match o(d.next()) {
                Some((k, x)) => got_s.push((k, x.1)),
                None => break,
            }
            let (l, h) = d.size_hint();
            assert_eq!((l, so(h)), (before.len() - got_s.len(), Some(before.len() - got_s.len())));
        }
    }
    ls.borrow_mut().push("end".to_string());
    {
        let mut d = c.drain();
        for _ in 0..take {
            match d.next() {
                Some((k, x)) => got_c.push((k, x.1)),
                None => break,
            }
        }
    }
    lc.borrow_mut().push("end".to_string());
    assert_eq!(got_s.len(), got_c.len());
    // what was yielded was dropped as it was (before "end"), the rest
    // with the Drain (also before "end")
    let mut all: Vec<(u32, u32)> = got_s.clone();
    assert!(s.is_empty() && o(s.iter().next()).is_none());
    assert_eq!(ls.borrow().len(), before.len() + 1);
    assert_eq!(lc.borrow().len(), before.len() + 1);
    assert_eq!(ls.borrow().last().map(|x| x.as_str()), Some("end"));
    let mut dropped: Vec<u32> = ls.borrow()[..before.len()].iter().map(|x| x[5..].parse().unwrap()).collect();
    dropped.sort();
    let mut keys: Vec<u32> = before.iter().map(|x| x.0).collect();
    keys.sort();
    assert_eq!(dropped, keys);
    all.sort();
    for x in &all {
        assert!(before.contains(x));
    }
    assert!(c.is_empty());
    churn(r, &mut s, &mut c, &ls, &lc, range);
    // a forgotten Drain: the map is left empty and usable
    if r.below(3) == 0 {
        std::mem::forget(s.drain());
        std::mem::forget(c.drain());
        assert_eq!((s.len(), s.is_empty()), (0, true));
        assert!(c.is_empty());
        churn(r, &mut s, &mut c, &ls, &lc, range);
    }
    drop(s);
    drop(c);
    4
}

fn sets(r: &mut Rng) -> usize {
    let mut s: SSet<u32> = SSet::new();
    let mut c: CSet<u32> = CSet::new();
    for _ in 0..r.below(50) {
        let k = r.below(80) as u32;
        s.insert(k);
        c.insert(k);
    }
    let m = 2 + r.below(3) as u32;
    let (mut ks, mut kc) = (Vec::new(), Vec::new());
    s.retain(|&k| {
        ks.push(k);
        k % m != 0
    });
    c.retain(|&k| {
        kc.push(k);
        k % m != 0
    });
    ks.sort();
    kc.sort();
    assert_eq!(ks, kc);
    let mut a = Vec::new();
    let mut it = s.iter();
    while let SOption::Some(x) = it.next() {
        a.push(*x);
    }
    a.sort();
    let mut b: Vec<u32> = c.iter().copied().collect();
    b.sort();
    assert_eq!(a, b);
    let mut d: Vec<u32> = Vec::new();
    let mut it = s.drain();
    assert_eq!(SEx::len(&it), c.len());
    while let SOption::Some(x) = it.next() {
        d.push(x);
    }
    drop(it);
    d.sort();
    let mut e: Vec<u32> = c.drain().collect();
    e.sort();
    assert_eq!(d, e);
    assert!(s.is_empty() && c.is_empty());
    s.insert(5);
    assert!(s.contains(&5) && s.len() == 1);
    3
}

fn main() {
    let mut n = 0;
    let mut r = Rng(78);
    for _ in 0..600 {
        n += set_ops(&mut r);
    }
    for _ in 0..300 {
        n += maps(&mut r);
    }
    for _ in 0..300 {
        n += sets(&mut r);
    }
    // the empty cases
    let (e, f): (SSet<E>, CSet<E>) = (SSet::new(), CSet::new());
    same("empty union", lite_items(e.union(&e)), core_items(f.union(&f)));
    assert_eq!(format!("{:?}", e.difference(&e)), format!("{:?}", f.difference(&f)));
    println!("set_ops_check: {} cases", n + 2);
}
