// Host-only: G51's BTreeMap and BTreeSet (std/collections.rs, a sorted
// Vec) against alloc's B-trees: random runs of every method, with the
// keys comparing by `k` alone and carrying a tag, so which key an
// operation keeps (insert, replace, append, from_iter's duplicates) must
// be alloc's. After each step the contents, Debug, len, first and last
// must match; the drops' order too (retain, append, clear, into_iter
// dropped part-way). The set operations must give the same elements with
// the same tags and the same size_hint at every step (alloc's strategies).
// Range: every pair of bounds, the panics' messages. Built and run by
// ../run.sh.
use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::{BTreeMap as CMap, BTreeSet as CSet};
use std::ops::Bound as CB;
use stdlite::collections::btree_map::Entry as SEntry;
use stdlite::collections::{BTreeMap as SMap, BTreeSet as SSet};
use stdlite::hash::{Hash as SHash, Hasher as SHasher};
use stdlite::iter::{Bound as SB, DoubleEndedIterator as SDe, Extend as SExt, FromIterator as SFrom, IntoIterator as SInto, Iterator as SIt};
use stdlite::option::Option as SOption;

thread_local! {
    static DROPS: RefCell<Vec<String>> = RefCell::new(Vec::new());
}

fn drops() -> Vec<String> {
    DROPS.with(|d| std::mem::take(&mut *d.borrow_mut()))
}

fn o<T>(x: SOption<T>) -> Option<T> {
    match x {
        SOption::Some(v) => Some(v),
        SOption::None => None,
    }
}

fn panic_msg<R>(f: impl FnOnce() -> R) -> Result<R, String> {
    // (quiet only here: a failed check still says why)
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f));
    std::panic::set_hook(prev);
    match res {
        Ok(r) => Ok(r),
        Err(e) => Err(match e.downcast::<String>() {
            Ok(s) => *s,
            Err(e) => e.downcast::<&str>().map(|s| s.to_string()).unwrap_or_default(),
        }),
    }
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

/// Compared, ordered and hashed by `k` alone; `tag` says which one it is;
/// its drop is logged.
#[derive(Debug)]
struct K {
    k: u32,
    tag: u32,
}
impl Clone for K {
    fn clone(&self) -> K {
        K { k: self.k, tag: self.tag }
    }
}
impl Drop for K {
    fn drop(&mut self) {
        DROPS.with(|d| d.borrow_mut().push(format!("k{}.{}", self.k, self.tag)));
    }
}
impl PartialEq for K {
    fn eq(&self, o: &K) -> bool {
        self.k == o.k
    }
}
impl Eq for K {}
impl PartialOrd for K {
    fn partial_cmp(&self, o: &K) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for K {
    fn cmp(&self, o: &K) -> Ordering {
        self.k.cmp(&o.k)
    }
}
impl std::hash::Hash for K {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        std::hash::Hash::hash(&self.k, h)
    }
}
impl SHash for K {
    fn hash<H: SHasher>(&self, h: &mut H) {
        SHash::hash(&self.k, h)
    }
}

/// A value whose drop is logged.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
struct D(u32);
impl SHash for D {
    fn hash<H: SHasher>(&self, h: &mut H) {
        SHash::hash(&self.0, h)
    }
}

/// A std Vec's items as std-lite's (for its FromIterator and Extend).
fn svec<T>(v: Vec<T>) -> stdlite::vec::Vec<T> {
    let mut s = stdlite::vec::Vec::new();
    for x in v {
        s.push(x);
    }
    s
}
impl Drop for D {
    fn drop(&mut self) {
        DROPS.with(|d| d.borrow_mut().push(format!("d{}", self.0)));
    }
}

/// Every `write` as its bytes.
#[derive(Default)]
struct Rec(Vec<Vec<u8>>);
impl std::hash::Hasher for Rec {
    fn finish(&self) -> u64 {
        0
    }
    fn write(&mut self, b: &[u8]) {
        self.0.push(b.to_vec());
    }
}
impl SHasher for Rec {
    fn finish(&self) -> u64 {
        0
    }
    fn write(&mut self, b: &[u8]) {
        self.0.push(b.to_vec());
    }
}

fn key(k: u32) -> K {
    K { k, tag: 0 }
}

fn sbound(b: &CB<u32>) -> SB<K> {
    match b {
        CB::Included(x) => SB::Included(key(*x)),
        CB::Excluded(x) => SB::Excluded(key(*x)),
        CB::Unbounded => SB::Unbounded,
    }
}

fn cbound(b: &CB<u32>) -> CB<K> {
    match b {
        CB::Included(x) => CB::Included(key(*x)),
        CB::Excluded(x) => CB::Excluded(key(*x)),
        CB::Unbounded => CB::Unbounded,
    }
}

type SM = SMap<K, D>;
type CM = CMap<K, D>;

fn lite_items(m: &SM) -> Vec<(u32, u32, u32)> {
    let mut v = Vec::new();
    let mut it = m.iter();
    while let SOption::Some((k, d)) = it.next() {
        v.push((k.k, k.tag, d.0));
    }
    v
}

fn core_items(m: &CM) -> Vec<(u32, u32, u32)> {
    m.iter().map(|(k, d)| (k.k, k.tag, d.0)).collect()
}

fn same(s: &SM, c: &CM, what: &str) {
    assert_eq!(lite_items(s), core_items(c), "{}", what);
    assert_eq!(s.len(), c.len(), "{} len", what);
    assert_eq!(format!("{:?}", s), format!("{:?}", c), "{} Debug", what);
    assert_eq!(o(s.first_key_value()).map(|e| e.0.tag), c.first_key_value().map(|e| e.0.tag));
    assert_eq!(o(s.last_key_value()).map(|e| e.0.tag), c.last_key_value().map(|e| e.0.tag));
}

/// Run on both: the same result, the same drops in the same order.
macro_rules! both {
    ($what:expr, $a:expr, $b:expr) => {{
        drops();
        let x = $a;
        let da = drops();
        let y = $b;
        let db = drops();
        assert_eq!(x, y, "{} result", $what);
        assert_eq!(da, db, "{} drops", $what);
    }};
}

fn maps(seed: u64) -> usize {
    let mut r = Rng(seed);
    let keys = 1 + r.below(if seed % 3 == 0 { 6 } else { 60 }) as u32;
    let mut s: SM = SMap::new();
    let mut c: CM = CMap::new();
    let mut tag = 0;
    let mut n = 0;
    for _ in 0..250 {
        tag += 1;
        let k = r.below(keys as u64) as u32;
        let v = r.below(1000) as u32;
        match r.below(20) {
            0..=3 => both!("insert", o(s.insert(K { k, tag }, D(v))).map(|d| d.0), c.insert(K { k, tag }, D(v)).map(|d| d.0)),
            4 => both!("get", o(s.get(&key(k))).map(|d| d.0), c.get(&key(k)).map(|d| d.0)),
            5 => both!("get_mut", o(s.get_mut(&key(k))).map(|d| { d.0 += 1; d.0 }), c.get_mut(&key(k)).map(|d| { d.0 += 1; d.0 })),
            6 => both!("remove", o(s.remove(&key(k))).map(|d| d.0), c.remove(&key(k)).map(|d| d.0)),
            7 => both!("remove_entry", o(s.remove_entry(&key(k))).map(|e| (e.0.tag, e.1 .0)), c.remove_entry(&key(k)).map(|e| (e.0.tag, e.1 .0))),
            8 => both!(
                "entry",
                match s.entry(K { k, tag }) {
                    SEntry::Occupied(mut e) => {
                        let old = e.insert(D(v)).0;
                        let t = e.key().tag;
                        if v % 3 == 0 {
                            let x = e.remove_entry();
                            format!("occ {} {} out {} {}", old, t, x.0.tag, x.1 .0)
                        } else {
                            format!("occ {} {} now {:?} {:?}", old, t, e.get(), e)
                        }
                    }
                    SEntry::Vacant(e) => {
                        let dbg = format!("{:?}", e);
                        if v % 2 == 0 {
                            format!("vac {} {}", dbg, e.insert(D(v)).0)
                        } else {
                            format!("vac {} {}", dbg, e.into_key().tag)
                        }
                    }
                },
                match c.entry(K { k, tag }) {
                    std::collections::btree_map::Entry::Occupied(mut e) => {
                        let old = e.insert(D(v)).0;
                        let t = e.key().tag;
                        if v % 3 == 0 {
                            let x = e.remove_entry();
                            format!("occ {} {} out {} {}", old, t, x.0.tag, x.1 .0)
                        } else {
                            format!("occ {} {} now {:?} {:?}", old, t, e.get(), e)
                        }
                    }
                    std::collections::btree_map::Entry::Vacant(e) => {
                        let dbg = format!("{:?}", e);
                        if v % 2 == 0 {
                            format!("vac {} {}", dbg, e.insert(D(v)).0)
                        } else {
                            format!("vac {} {}", dbg, e.into_key().tag)
                        }
                    }
                }
            ),
            9 => both!(
                "or_insert",
                (s.entry(K { k, tag }).or_insert(D(v)).0, s.entry(K { k, tag: tag + 1000 }).and_modify(|d| d.0 += 1).or_default().0, s.entry(key(k)).or_insert_with_key(|q| D(q.k)).0),
                (c.entry(K { k, tag }).or_insert(D(v)).0, c.entry(K { k, tag: tag + 1000 }).and_modify(|d| d.0 += 1).or_default().0, c.entry(key(k)).or_insert_with_key(|q| D(q.k)).0)
            ),
            10 => both!("pop_first", o(s.pop_first()).map(|e| (e.0.tag, e.1 .0)), c.pop_first().map(|e| (e.0.tag, e.1 .0))),
            11 => both!("pop_last", o(s.pop_last()).map(|e| (e.0.tag, e.1 .0)), c.pop_last().map(|e| (e.0.tag, e.1 .0))),
            12 => both!(
                "first/last_entry",
                (o(s.first_entry()).map(|mut e| { e.get_mut().0 += 7; e.key().tag }), o(s.last_entry()).map(|e| if v % 2 == 0 { e.remove().0 } else { e.into_mut().0 })),
                (c.first_entry().map(|mut e| { e.get_mut().0 += 7; e.key().tag }), c.last_entry().map(|e| if v % 2 == 0 { e.remove().0 } else { e.into_mut().0 }))
            ),
            13 => {
                let m = 2 + v % 4;
                let (mut la, mut lb) = (Vec::new(), Vec::new());
                both!(
                    "retain",
                    s.retain(|q, d| {
                        la.push(q.tag);
                        d.0 += 1;
                        q.k % m != 0
                    }),
                    c.retain(|q, d| {
                        lb.push(q.tag);
                        d.0 += 1;
                        q.k % m != 0
                    })
                );
                assert_eq!(la, lb);
            }
            14 => {
                // append a fresh map (equal keys: self's key, other's value)
                let len = r.below(12) as u32;
                let mut a: SM = SMap::new();
                let mut b: CM = CMap::new();
                for i in 0..len {
                    let q = r.below(keys as u64 + 3) as u32;
                    tag += 1;
                    a.insert(K { k: q, tag }, D(5000 + i));
                    b.insert(K { k: q, tag }, D(5000 + i));
                }
                drops();
                both!("append", { s.append(&mut a); a.len() }, { c.append(&mut b); b.len() });
            }
            15 => {
                both!(
                    "split_off",
                    { let t = s.split_off(&key(k)); let x = lite_items(&t); drop(t); x },
                    { let t = c.split_off(&key(k)); let x = core_items(&t); drop(t); x }
                );
            }
            16 => {
                // range over a random pair of bounds (both panics too)
                let pick = |r: &mut Rng| match r.below(3) {
                    0 => CB::Unbounded,
                    1 => CB::Included(r.below(keys as u64 + 2) as u32),
                    _ => CB::Excluded(r.below(keys as u64 + 2) as u32),
                };
                let (lo, hi) = (pick(&mut r), pick(&mut r));
                let a = panic_msg(|| {
                    let mut it = s.range((sbound(&lo), sbound(&hi)));
                    let dbg = format!("{:?}", it);
                    let mut v = Vec::new();
                    if let SOption::Some((q, _)) = SDe::next_back(&mut it) {
                        v.push(q.tag);
                    }
                    while let SOption::Some((q, _)) = it.next() {
                        v.push(q.tag);
                    }
                    let (l, h) = it.size_hint();
                    (dbg, v, l, o(h))
                });
                let b = panic_msg(|| {
                    let mut it = c.range((cbound(&lo), cbound(&hi)));
                    let dbg = format!("{:?}", it);
                    let mut v = Vec::new();
                    if let Some((q, _)) = it.next_back() {
                        v.push(q.tag);
                    }
                    for (q, _) in it.by_ref() {
                        v.push(q.tag);
                    }
                    let (l, h) = it.size_hint();
                    (dbg, v, l, h)
                });
                assert_eq!(a, b, "range {:?} {:?}", lo, hi);
                let a = panic_msg(|| {
                    let mut it = s.range_mut((sbound(&lo), sbound(&hi)));
                    while let SOption::Some((_, d)) = it.next() {
                        d.0 += 2;
                    }
                });
                let b = panic_msg(|| {
                    for (_, d) in c.range_mut((cbound(&lo), cbound(&hi))) {
                        d.0 += 2;
                    }
                });
                assert_eq!(a, b);
                drops();
            }
            17 => {
                // extract_if over a range, taking a few
                let lo = r.below(keys as u64) as u32;
                let take = r.below(4) as usize;
                let m = 2 + v % 3;
                both!(
                    "extract_if",
                    {
                        let mut it = s.extract_if((SB::Included(key(lo)), SB::Unbounded), |q, d| { d.0 += 1; q.k % m == 0 });
                        let mut got = Vec::new();
                        for _ in 0..take {
                            match o(it.next()) {
                                Some(e) => got.push((e.0.tag, e.1 .0)),
                                None => break,
                            }
                        }
                        got
                    },
                    {
                        let mut it = c.extract_if(key(lo).., |q, d| { d.0 += 1; q.k % m == 0 });
                        let mut got = Vec::new();
                        for _ in 0..take {
                            match it.next() {
                                Some(e) => got.push((e.0.tag, e.1 .0)),
                                None => break,
                            }
                        }
                        got
                    }
                );
            }
            18 => {
                // the iterators: both ends, the Debug forms, the lengths
                let mut a = Vec::new();
                let mut it = s.iter();
                let h0 = it.size_hint();
                while let SOption::Some((q, _)) = SDe::next_back(&mut it) {
                    a.push(q.tag);
                    if let SOption::Some((q, _)) = it.next() {
                        a.push(q.tag);
                    }
                }
                let mut b = Vec::new();
                let mut it = c.iter();
                let g0 = it.size_hint();
                while let Some((q, _)) = it.next_back() {
                    b.push(q.tag);
                    if let Some((q, _)) = it.next() {
                        b.push(q.tag);
                    }
                }
                assert_eq!(a, b);
                assert_eq!((h0.0, o(h0.1)), g0);
                assert_eq!(format!("{:?}", s.iter()), format!("{:?}", c.iter()));
                assert_eq!(format!("{:?}", s.keys()), format!("{:?}", c.keys()));
                assert_eq!(format!("{:?}", s.values()), format!("{:?}", c.values()));
                let mut vm = s.values_mut();
                while let SOption::Some(d) = vm.next() {
                    d.0 += 1;
                }
                for d in c.values_mut() {
                    d.0 += 1;
                }
                let mut im = s.iter_mut();
                if let SOption::Some((_, d)) = SDe::next_back(&mut im) {
                    d.0 *= 2;
                }
                if let Some((_, d)) = c.iter_mut().next_back() {
                    d.0 *= 2;
                }
                drops();
            }
            _ => {
                // through clones: into_iter dropped part-way, into_keys,
                // into_values; Eq, Ord, Hash against a second map
                let (a, b) = (s.clone(), c.clone());
                drops();
                both!(
                    "into_iter",
                    {
                        let mut it = SInto::into_iter(a);
                        let x = o(SDe::next_back(&mut it)).map(|e| (e.0.tag, e.1 .0));
                        let y = o(it.next()).map(|e| (e.0.tag, e.1 .0));
                        let dbg = format!("{:?}", it);
                        (x, y, dbg)
                    },
                    {
                        let mut it = b.into_iter();
                        let x = it.next_back().map(|e| (e.0.tag, e.1 .0));
                        let y = it.next().map(|e| (e.0.tag, e.1 .0));
                        let dbg = format!("{:?}", it);
                        (x, y, dbg)
                    }
                );
                let ks: Vec<u32> = { let mut it = s.clone().into_keys(); let mut v = Vec::new(); while let SOption::Some(q) = it.next() { v.push(q.tag) } v };
                assert_eq!(ks, c.clone().into_keys().map(|q| q.tag).collect::<Vec<_>>());
                let vs: Vec<u32> = { let mut it = s.clone().into_values(); let mut v = Vec::new(); while let SOption::Some(d) = SDe::next_back(&mut it) { v.push(d.0) } v };
                assert_eq!(vs, c.clone().into_values().rev().map(|d| d.0).collect::<Vec<_>>());
                let mut s2 = s.clone();
                let mut c2 = c.clone();
                if r.below(2) == 0 {
                    s2.insert(K { k, tag: 1 }, D(v));
                    c2.insert(K { k, tag: 1 }, D(v));
                }
                assert_eq!(s == s2, c == c2);
                assert_eq!(s.partial_cmp(&s2), c.partial_cmp(&c2));
                assert_eq!(s.cmp(&s2), c.cmp(&c2));
                assert_eq!(s2.cmp(&s), c2.cmp(&c));
                let mut h1 = Rec::default();
                SHash::hash(&s, &mut h1);
                let mut h2 = Rec::default();
                std::hash::Hash::hash(&c, &mut h2);
                assert_eq!(h1.0, h2.0);
                if v % 10 == 0 {
                    both!("clear", s.clear(), c.clear());
                }
                drops();
            }
        }
        same(&s, &c, "step");
        n += 1;
    }
    // FromIterator with repeats (the last kept), Extend, Index
    let mut pairs: Vec<(u32, u32)> = Vec::new();
    for i in 0..r.below(40) as u32 {
        pairs.push((r.below(keys as u64) as u32, i));
    }
    drops();
    let a: SM = SFrom::from_iter(svec(pairs.iter().map(|&(k, t)| (K { k, tag: t }, D(t))).collect()));
    let da = drops();
    let b: CM = pairs.iter().map(|&(k, t)| (K { k, tag: t }, D(t))).collect();
    assert_eq!(da, drops(), "from_iter drops");
    same(&a, &b, "from_iter");
    let mut a = a;
    let mut b = b;
    both!("extend", SExt::extend(&mut a, svec(pairs.iter().map(|&(k, t)| (K { k, tag: t + 100 }, D(t))).collect())), b.extend(pairs.iter().map(|&(k, t)| (K { k, tag: t + 100 }, D(t)))));
    same(&a, &b, "extend");
    if let Some(&(k, _)) = pairs.first() {
        assert_eq!(a[&key(k)].0, b[&key(k)].0);
    }
    assert_eq!(panic_msg(|| a[&key(9999)].0), panic_msg(|| b[&key(9999)].0));
    drop(a);
    drop(b);
    drops();
    n + 1
}

fn lite_set(s: &SSet<K>) -> Vec<(u32, u32)> {
    let mut v = Vec::new();
    let mut it = s.iter();
    while let SOption::Some(x) = it.next() {
        v.push((x.k, x.tag));
    }
    v
}

fn core_set(s: &CSet<K>) -> Vec<(u32, u32)> {
    s.iter().map(|x| (x.k, x.tag)).collect()
}

/// Each item (k, tag) and the size_hint before it and at the end.
fn walk_lite<'a, I: SIt<Item = &'a K>>(mut it: I) -> Vec<(u32, u32, usize, Option<usize>)> {
    let mut v = Vec::new();
    loop {
        let (l, h) = it.size_hint();
        match it.next() {
            SOption::Some(x) => v.push((x.k, x.tag, l, o(h))),
            SOption::None => {
                v.push((0, 0, l, o(h)));
                return v;
            }
        }
    }
}

fn walk_core<'a, I: Iterator<Item = &'a K>>(mut it: I) -> Vec<(u32, u32, usize, Option<usize>)> {
    let mut v = Vec::new();
    loop {
        let (l, h) = it.size_hint();
        match it.next() {
            Some(x) => v.push((x.k, x.tag, l, h)),
            None => {
                v.push((0, 0, l, h));
                return v;
            }
        }
    }
}

fn sets(seed: u64) -> usize {
    let mut r = Rng(seed);
    let mut n = 0;
    for _ in 0..40 {
        // sizes far apart now and then (the search strategies)
        let range = 1 + r.below(200) as u32;
        let na = if r.below(3) == 0 { r.below(4) } else { r.below(120) };
        let nb = if r.below(3) == 0 { r.below(4) } else { r.below(120) };
        let (mut sa, mut sb) = (SSet::new(), SSet::new());
        let (mut ca, mut cb) = (CSet::new(), CSet::new());
        for i in 0..na as u32 {
            let k = r.below(range as u64) as u32;
            assert_eq!(sa.insert(K { k, tag: 10000 + i }), ca.insert(K { k, tag: 10000 + i }));
        }
        for i in 0..nb as u32 {
            let k = r.below(range as u64) as u32;
            assert_eq!(sb.insert(K { k, tag: 20000 + i }), cb.insert(K { k, tag: 20000 + i }));
        }
        drops();
        for (x, y, cx, cy) in [(&sa, &sb, &ca, &cb), (&sb, &sa, &cb, &ca)] {
            assert_eq!(walk_lite(x.union(y)), walk_core(cx.union(cy)), "union");
            assert_eq!(walk_lite(x.intersection(y)), walk_core(cx.intersection(cy)), "intersection {} {}", x.len(), y.len());
            assert_eq!(walk_lite(x.difference(y)), walk_core(cx.difference(cy)), "difference {} {}", x.len(), y.len());
            assert_eq!(walk_lite(x.symmetric_difference(y)), walk_core(cx.symmetric_difference(cy)), "symmetric_difference");
            // a clone part-way goes on the same
            let mut d = x.difference(y);
            let _ = d.next();
            assert_eq!(walk_lite(d.clone()), walk_lite(d));
            assert_eq!(x.is_subset(y), cx.is_subset(cy));
            assert_eq!(x.is_superset(y), cx.is_superset(cy));
            assert_eq!(x.is_disjoint(y), cx.is_disjoint(cy));
            assert_eq!(lite_set(&(x | y)), core_set(&(cx | cy)));
            assert_eq!(lite_set(&(x & y)), core_set(&(cx & cy)));
            assert_eq!(lite_set(&(x ^ y)), core_set(&(cx ^ cy)));
            assert_eq!(lite_set(&(x - y)), core_set(&(cx - cy)));
            drops();
            n += 12;
        }
        assert_eq!(format!("{:?}", sa), format!("{:?}", ca));
        assert_eq!(format!("{:?}", sa.iter()), format!("{:?}", ca.iter()));
        assert_eq!(sa == sb, ca == cb);
        assert_eq!(sa.partial_cmp(&sb), ca.partial_cmp(&cb));
        assert_eq!(sa.cmp(&sb), ca.cmp(&cb));
        // the element methods
        for _ in 0..30 {
            let k = r.below(range as u64) as u32;
            let t = 30000 + r.below(1000) as u32;
            match r.below(9) {
                0 => both!("set insert", sa.insert(K { k, tag: t }), ca.insert(K { k, tag: t })),
                1 => both!("set replace", o(sa.replace(K { k, tag: t })).map(|x| x.tag), ca.replace(K { k, tag: t }).map(|x| x.tag)),
                2 => both!("set take", o(sa.take(&key(k))).map(|x| x.tag), ca.take(&key(k)).map(|x| x.tag)),
                3 => both!("set remove/get", (sa.remove(&key(k)), o(sa.get(&key(k + 1))).map(|x| x.tag), sa.contains(&key(k + 2))), (ca.remove(&key(k)), ca.get(&key(k + 1)).map(|x| x.tag), ca.contains(&key(k + 2)))),
                4 => both!("set pop", (o(sa.pop_first()).map(|x| x.tag), o(sa.pop_last()).map(|x| x.tag), o(sa.first()).map(|x| x.tag), o(sa.last()).map(|x| x.tag)), (ca.pop_first().map(|x| x.tag), ca.pop_last().map(|x| x.tag), ca.first().map(|x| x.tag), ca.last().map(|x| x.tag))),
                5 => {
                    let m = 2 + t % 5;
                    both!("set retain", sa.retain(|x| x.k % m != 0), ca.retain(|x| x.k % m != 0));
                }
                6 => {
                    let (mut a2, mut c2) = (sb.clone(), cb.clone());
                    drops();
                    both!("set append", { sa.append(&mut a2); a2.len() }, { ca.append(&mut c2); c2.len() });
                }
                7 => {
                    both!("set split_off", { let x = sa.split_off(&key(k)); lite_set(&x) }, { let x = ca.split_off(&key(k)); core_set(&x) });
                }
                _ => {
                    let hi = k + r.below(30) as u32;
                    let a = panic_msg(|| {
                        let mut it = sa.range((SB::Excluded(key(k)), SB::Included(key(hi))));
                        let mut v = Vec::new();
                        while let SOption::Some(x) = SDe::next_back(&mut it) {
                            v.push(x.tag);
                        }
                        v
                    });
                    let b = panic_msg(|| ca.range((CB::Excluded(key(k)), CB::Included(key(hi)))).rev().map(|x| x.tag).collect::<Vec<_>>());
                    assert_eq!(a, b);
                    assert_eq!(panic_msg(|| o(sa.range((SB::Excluded(key(k)), SB::Excluded(key(k)))).next()).is_some()), panic_msg(|| ca.range((CB::Excluded(key(k)), CB::Excluded(key(k)))).next().is_some()));
                    assert_eq!(panic_msg(|| o(sa.range((SB::Included(key(k + 1)), SB::Included(key(k)))).next()).is_some()), panic_msg(|| ca.range(key(k + 1)..=key(k)).next().is_some()));
                    let taken: Vec<u32> = { let mut it = sa.extract_if((SB::Unbounded, SB::Excluded(key(hi))), |x| x.k % 3 == 0); let mut v = Vec::new(); while let SOption::Some(x) = it.next() { v.push(x.tag) } v };
                    assert_eq!(taken, ca.extract_if(..key(hi), |x| x.k % 3 == 0).map(|x| x.tag).collect::<Vec<_>>());
                    drops();
                }
            }
            assert_eq!(lite_set(&sa), core_set(&ca));
            n += 1;
        }
        // FromIterator (the last of equal ones kept), into_iter, Hash
        let ks: Vec<u32> = (0..r.below(30)).map(|_| r.below(range as u64) as u32).collect();
        drops();
        let a: SSet<K> = SFrom::from_iter(svec(ks.iter().enumerate().map(|(i, &k)| K { k, tag: i as u32 }).collect()));
        let da = drops();
        let b: CSet<K> = ks.iter().enumerate().map(|(i, &k)| K { k, tag: i as u32 }).collect();
        assert_eq!(da, drops());
        assert_eq!(lite_set(&a), core_set(&b));
        let mut h1 = Rec::default();
        SHash::hash(&a, &mut h1);
        let mut h2 = Rec::default();
        std::hash::Hash::hash(&b, &mut h2);
        assert_eq!(h1.0, h2.0);
        let x: Vec<u32> = { let mut it = SInto::into_iter(a); let mut v = Vec::new(); while let SOption::Some(q) = SDe::next_back(&mut it) { v.push(q.tag) } v };
        assert_eq!(x, b.into_iter().rev().map(|q| q.tag).collect::<Vec<_>>());
        drops();
    }
    n
}

fn main() {
    let mut n = 0;
    for seed in 0..80 {
        n += maps(seed);
    }
    for seed in 0..30 {
        n += sets(1000 + seed);
    }
    println!("btree_check: {} cases", n);
}
