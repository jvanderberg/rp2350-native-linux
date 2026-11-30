// Host-only: std-lite's Hash, Hasher, DefaultHasher, Borrow, HashMap and
// HashSet (std/hash.rs, borrow.rs, collections.rs) against core and std.
//  - Hash: a recording Hasher (only `write` and `finish` written) sees
//    the same stream of writes from std-lite's impls as from core's.
//  - DefaultHasher is FNV-1a 64 (a reference with wrapping_mul).
//  - HashMap and HashSet: long random runs of every method against std's,
//    with the contents compared in sorted order after each step (the
//    iteration order is std-lite's own), and every entry dropped exactly
//    once. Built and run by ../run.sh.

use std::cell::Cell;
use std::collections::{HashMap as CMap, HashSet as CSet};
use stdlite::collections::hash_map::Entry as SEntry;
use stdlite::collections::{HashMap as SMap, HashSet as SSet};
use stdlite::hash::{Hash as SHash, Hasher as SHasher};
use stdlite::iter::{ExactSizeIterator as SEx, IntoIterator as SInto, Iterator as SIt};
use stdlite::option::Option as SOption;
use stdlite::string::String as SString;

fn o<T>(x: SOption<T>) -> Option<T> {
    match x {
        SOption::Some(v) => Some(v),
        SOption::None => None,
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

fn core_stream<T: std::hash::Hash + ?Sized>(x: &T) -> Vec<Vec<u8>> {
    let mut r = Rec::default();
    x.hash(&mut r);
    r.0
}

fn lite_stream<T: SHash + ?Sized>(x: &T) -> Vec<Vec<u8>> {
    let mut r = Rec::default();
    x.hash(&mut r);
    r.0
}

macro_rules! same {
    ($c:expr, $s:expr) => {
        assert_eq!(core_stream($c), lite_stream($s), "{}", stringify!($c));
    };
    ($x:expr) => {
        same!($x, $x)
    };
}

fn fnv(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn sv<T: Clone>(v: &[T]) -> stdlite::vec::Vec<T> {
    let mut w = stdlite::vec::Vec::new();
    for x in v {
        w.push(x.clone());
    }
    w
}

fn ss(s: &str) -> SString {
    SString::from(s)
}

pub struct Rng(u64);
impl Rng {
    pub fn below(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 33) % n
    }
}

thread_local! {
    static LIVE: Cell<i64> = Cell::new(0);
}

/// A value that counts how many of it are alive.
#[derive(Debug, PartialEq, Eq)]
struct D(u32);
impl D {
    fn new(x: u32) -> D {
        LIVE.with(|l| l.set(l.get() + 1));
        D(x)
    }
}
impl Clone for D {
    fn clone(&self) -> D {
        D::new(self.0)
    }
}
impl Drop for D {
    fn drop(&mut self) {
        LIVE.with(|l| l.set(l.get() - 1));
    }
}
impl Default for D {
    fn default() -> D {
        D::new(0)
    }
}

fn sorted_s(m: &SMap<u32, D>) -> Vec<(u32, u32)> {
    let mut v = Vec::new();
    let mut it = m.iter();
    let n = SEx::len(&it);
    while let SOption::Some((k, d)) = SIt::next(&mut it) {
        v.push((*k, d.0));
    }
    assert_eq!(v.len(), n, "iter's len");
    v.sort();
    v
}

fn sorted_c(m: &CMap<u32, D>) -> Vec<(u32, u32)> {
    let mut v: Vec<(u32, u32)> = m.iter().map(|(k, d)| (*k, d.0)).collect();
    v.sort();
    v
}

fn main() {
    let steps = checks();
    assert_eq!(stdlite::intrinsics::live_blocks(), 0, "a block leaked");
    println!("hash_check ok ({} map steps)", steps);
}

fn checks() -> usize {
    // ---- Hash: the same writes as core's ----
    for x in [0u8, 1, 0x7f, 0xff] {
        same!(&x);
        same!(&(x as i8));
    }
    for x in [0u64, 1, 0x1234_5678_9abc_def0, u64::MAX] {
        same!(&(x as u16));
        same!(&(x as u32));
        same!(&x);
        same!(&(x as usize));
        same!(&(x as i16));
        same!(&(x as i32));
        same!(&(x as i64));
        same!(&(x as isize));
    }
    same!(&true);
    same!(&false);
    for c in ['a', '\0', 'é', '🦀'] {
        same!(&c);
    }
    for s in ["", "a", "héllo", "two words"] {
        same!(s);
        same!(&s);
        same!(&String::from(s), &ss(s));
    }
    same!(&());
    same!(&(1u8,));
    same!(&(1u8, 2u32));
    same!(&(1u8, "x", 3i64));
    same!(&(1u8, 2u16, 3u32, 'z'));
    same!(&(&5u32, &&"r"));
    let mut m5 = 5u32;
    same!(&&mut m5);
    let ints: [u32; 4] = [1, 2, 3, 0xdead_beef];
    same!(&ints[..]);
    same!(&ints[..0]);
    same!(&[1u8, 2, 3][..]);
    same!(&[1i64, -2][..]);
    same!(&[true, false][..]);
    same!(&["a", "bc"][..]);
    same!(&[(1u8, 'x'), (2, 'y')][..]);
    same!(&vec![1u16, 2, 3], &sv(&[1u16, 2, 3]));
    same!(&Vec::<u32>::new(), &sv::<u32>(&[]));
    same!(&vec![vec![1u8], vec![]], &{
        let mut w = stdlite::vec::Vec::new();
        w.push(sv(&[1u8]));
        w.push(sv::<u8>(&[]));
        w
    });
    same!(&Box::new(7u32), &stdlite::boxed::Box::new(7u32));
    same!(&Some(3u32), &SOption::Some(3u32));
    same!(&None::<u32>, &SOption::None::<u32>);
    same!(&Some("s"), &SOption::Some("s"));
    same!(&Ok::<u8, u32>(1), &stdlite::result::Result::Ok::<u8, u32>(1));
    same!(&Err::<u8, u32>(2), &stdlite::result::Result::Err::<u8, u32>(2));
    for ord in [std::cmp::Ordering::Less, std::cmp::Ordering::Equal, std::cmp::Ordering::Greater] {
        same!(&ord);
    }
    same!(&(3u8..9u8), &stdlite::ops::Range { start: 3u8, end: 9u8 });
    // G63's ranges and G71's Bound
    same!(&(3u8..), &stdlite::ops::RangeFrom { start: 3u8 });
    same!(&(..9u32), &stdlite::ops::RangeTo { end: 9u32 });
    same!(&(..=9i16), &stdlite::ops::RangeToInclusive { end: 9i16 });
    same!(&(..), &stdlite::ops::RangeFull);
    same!(&std::ops::Bound::Included(4u8), &stdlite::ops::Bound::Included(4u8));
    same!(&std::ops::Bound::Excluded("x"), &stdlite::ops::Bound::Excluded("x"));
    same!(&std::ops::Bound::<u64>::Unbounded, &stdlite::ops::Bound::<u64>::Unbounded);

    // ---- DefaultHasher: FNV-1a 64 ----
    for s in ["", "a", "foobar", "a much longer string, with some bytes: \u{1f980}"] {
        let mut h = stdlite::hash::DefaultHasher::new();
        SHasher::write(&mut h, s.as_bytes());
        assert_eq!(SHasher::finish(&h), fnv(s.as_bytes()), "fnv {:?}", s);
        let mut bytes = s.as_bytes().to_vec();
        bytes.push(0xff);
        let mut h = stdlite::hash::DefaultHasher::new();
        SHash::hash(s, &mut h);
        assert_eq!(SHasher::finish(&h), fnv(&bytes));
    }
    // the published FNV-1a 64 test vectors
    assert_eq!(fnv(b""), 0xcbf29ce484222325);
    assert_eq!(fnv(b"a"), 0xaf63dc4c8601ec8c);
    assert_eq!(fnv(b"foobar"), 0x85944171f73967e8);

    // ---- HashMap<u32, D>: random runs against std's ----
    let mut steps = 0;
    for seed in 0..60u64 {
        let mut r = Rng(seed);
        let keys = 1 + r.below(if seed % 3 == 0 { 8 } else { 200 });
        let mut s: SMap<u32, D> = if seed % 2 == 0 { SMap::new() } else { SMap::with_capacity(r.below(40) as usize) };
        let mut c: CMap<u32, D> = CMap::new();
        for _ in 0..600 {
            let k = r.below(keys) as u32;
            let v = r.below(1000) as u32;
            let what = r.below(14);
            let (a, b) = match what {
                0 | 1 | 2 => (format!("{:?}", o(s.insert(k, D::new(v)))), format!("{:?}", c.insert(k, D::new(v)))),
                3 => (format!("{:?}", o(s.get(&k))), format!("{:?}", c.get(&k))),
                4 => {
                    let x = o(s.get_mut(&k)).map(|d| {
                        d.0 += 1;
                        d.0
                    });
                    let y = c.get_mut(&k).map(|d| {
                        d.0 += 1;
                        d.0
                    });
                    (format!("{:?}", x), format!("{:?}", y))
                }
                5 => (format!("{}", s.contains_key(&k)), format!("{}", c.contains_key(&k))),
                6 | 7 => (format!("{:?}", o(s.remove(&k))), format!("{:?}", c.remove(&k))),
                8 => (format!("{:?}", o(s.remove_entry(&k))), format!("{:?}", c.remove_entry(&k))),
                9 => {
                    let x = s.entry(k).or_insert(D::new(v)).0;
                    let y = c.entry(k).or_insert(D::new(v)).0;
                    (format!("{}", x), format!("{}", y))
                }
                10 => {
                    let x = s.entry(k).or_default().0;
                    let y = c.entry(k).or_default().0;
                    (format!("{}", x), format!("{}", y))
                }
                11 => {
                    let x = match s.entry(k) {
                        SEntry::Occupied(mut e) => {
                            assert_eq!(*e.key(), k);
                            let old = e.insert(D::new(v));
                            if v % 2 == 0 {
                                format!("occ {:?} removed {:?}", old, e.remove())
                            } else {
                                format!("occ {:?} now {:?}", old, e.get())
                            }
                        }
                        SEntry::Vacant(e) => {
                            assert_eq!(*e.key(), k);
                            format!("vac {:?}", e.insert(D::new(v)))
                        }
                    };
                    let y = match c.entry(k) {
                        std::collections::hash_map::Entry::Occupied(mut e) => {
                            let old = e.insert(D::new(v));
                            if v % 2 == 0 {
                                format!("occ {:?} removed {:?}", old, e.remove())
                            } else {
                                format!("occ {:?} now {:?}", old, e.get())
                            }
                        }
                        std::collections::hash_map::Entry::Vacant(e) => format!("vac {:?}", e.insert(D::new(v))),
                    };
                    (x, y)
                }
                12 => {
                    if r.below(20) == 0 {
                        s.clear();
                        c.clear();
                    }
                    (format!("{} {}", s.len(), s.is_empty()), format!("{} {}", c.len(), c.is_empty()))
                }
                _ => {
                    let n = r.below(30) as usize;
                    s.reserve(n);
                    c.reserve(n);
                    (format!("{}", s.len()), format!("{}", c.len()))
                }
            };
            assert_eq!(a, b, "seed {} step {}", seed, steps);
            assert_eq!(s.len(), c.len());
            assert_eq!(sorted_s(&s), sorted_c(&c), "seed {} step {}", seed, steps);
            steps += 1;
        }
        // values_mut, iter_mut, keys, values, Index, clone, eq
        {
            let mut it = s.values_mut();
            while let SOption::Some(d) = SIt::next(&mut it) {
                d.0 *= 2;
            }
        }
        for d in c.values_mut() {
            d.0 *= 2;
        }
        {
            let mut it = s.iter_mut();
            while let SOption::Some((k, d)) = SIt::next(&mut it) {
                d.0 += *k;
            }
        }
        for (k, d) in c.iter_mut() {
            d.0 += *k;
        }
        assert_eq!(sorted_s(&s), sorted_c(&c));
        let mut ks: Vec<u32> = Vec::new();
        let mut it = s.keys();
        while let SOption::Some(k) = SIt::next(&mut it) {
            ks.push(*k);
            assert_eq!(s[k].0, c[k].0);
        }
        ks.sort();
        let mut kc: Vec<u32> = c.keys().copied().collect();
        kc.sort();
        assert_eq!(ks, kc);
        let mut vs: Vec<u32> = Vec::new();
        let mut it = s.values();
        while let SOption::Some(d) = SIt::next(&mut it) {
            vs.push(d.0);
        }
        vs.sort();
        let mut vc: Vec<u32> = c.values().map(|d| d.0).collect();
        vc.sort();
        assert_eq!(vs, vc);
        let s2 = s.clone();
        assert!(s2 == s);
        let mut s3 = s.clone();
        if let Some(k) = o(SIt::next(&mut s3.keys())).copied() {
            s3.insert(k, D::new(123456));
            assert!(!(s3 == s));
        }
        // into_iter (partly taken: the rest drop with it), into_keys,
        // into_values
        let total = s.len();
        let mut it = SInto::into_iter(s2);
        let mut taken = Vec::new();
        for _ in 0..total / 2 {
            if let SOption::Some((k, d)) = SIt::next(&mut it) {
                taken.push((k, d.0));
            }
        }
        assert_eq!(SEx::len(&it), total - total / 2);
        drop(it);
        assert_eq!(taken.len(), total / 2);
        let mut it = s3.clone().into_keys();
        let mut n = 0;
        while let SOption::Some(_) = SIt::next(&mut it) {
            n += 1;
        }
        assert_eq!(n, s3.len());
        let mut it = s3.into_values();
        while let SOption::Some(_) = SIt::next(&mut it) {}
        drop(s);
        drop(c);
        assert_eq!(LIVE.with(|l| l.get()), 0, "every D dropped once (seed {})", seed);
    }

    // ---- String keys, looked up by &str (Borrow) ----
    let mut s: SMap<SString, u32> = SMap::new();
    let mut c: CMap<String, u32> = CMap::new();
    let words = ["", "a", "b", "ab", "ba", "héllo", "🦀", "longer key here"];
    for (i, w) in words.iter().enumerate() {
        assert_eq!(o(s.insert(ss(w), i as u32)), c.insert(w.to_string(), i as u32));
    }
    for w in words.iter().chain(["zz", "A"].iter()) {
        assert_eq!(o(s.get(*w)).copied(), c.get(*w).copied());
        assert_eq!(s.contains_key(*w), c.contains_key(*w));
        assert_eq!(o(s.get(&ss(w))).copied(), c.get(&w.to_string()).copied());
    }
    assert_eq!(s["héllo"], c["héllo"]);
    assert_eq!(o(s.remove("ab")), c.remove("ab"));
    assert_eq!(o(s.get_key_value("b")).map(|(k, v)| (k.as_str().to_string(), *v)), c.get_key_value("b").map(|(k, v)| (k.clone(), *v)));
    *s.entry(ss("new")).or_insert(0) += 5;
    *c.entry("new".to_string()).or_insert(0) += 5;
    assert_eq!(o(s.get("new")).copied(), Some(5));
    // Vec<u8> keys by &[u8]
    let mut b: SMap<stdlite::vec::Vec<u8>, u8> = SMap::new();
    b.insert(sv(&[1u8, 2]), 3);
    assert_eq!(o(b.get(&[1u8, 2][..])).copied(), Some(3));
    assert_eq!(o(b.get(&[1u8][..])).copied(), None);
    // Debug: one entry (order-free), and empty
    let mut one: SMap<u32, &str> = SMap::new();
    one.insert(7, "x");
    assert_eq!(format!("{:?}", one), format!("{:?}", CMap::from([(7u32, "x")])));
    assert_eq!(format!("{:?}", SMap::<u32, u32>::new()), format!("{:?}", CMap::<u32, u32>::new()));
    // a long collect and extend (growth through every size)
    let m: SMap<u32, u32> = SIt::collect(PairIter(0, 5000));
    assert_eq!(m.len(), 5000);
    for i in 0..5000u32 {
        assert_eq!(o(m.get(&i)).copied(), Some(i * 3));
    }
    let mut m2 = m.clone();
    stdlite::iter::Extend::extend(&mut m2, PairIter(4000, 6000));
    assert_eq!(m2.len(), 6000);
    for i in 0..6000u32 {
        assert_eq!(o(m2.remove(&i)), Some(i * 3));
    }
    assert!(m2.is_empty());

    // ---- HashSet<u32> against std's ----
    for seed in 0..40u64 {
        let mut r = Rng(1000 + seed);
        let mut s: SSet<u32> = SSet::new();
        let mut c: CSet<u32> = CSet::new();
        for step in 0..400 {
            let k = r.below(60) as u32;
            let (a, b) = match r.below(7) {
                0 | 1 => (s.insert(k), c.insert(k)),
                2 => (s.contains(&k), c.contains(&k)),
                3 => (s.remove(&k), c.remove(&k)),
                4 => (o(s.take(&k)).is_some(), c.take(&k).is_some()),
                5 => (o(s.get(&k)).copied() == Some(k), c.get(&k).copied() == Some(k)),
                _ => (o(s.replace(k)).is_some(), c.replace(k).is_some()),
            };
            assert_eq!(a, b, "set seed {} step {}", seed, step);
            assert_eq!(s.len(), c.len());
        }
        let mut v: Vec<u32> = Vec::new();
        let mut it = s.iter();
        while let SOption::Some(x) = SIt::next(&mut it) {
            v.push(*x);
        }
        v.sort();
        let mut w: Vec<u32> = c.iter().copied().collect();
        w.sort();
        assert_eq!(v, w);
        let t: SSet<u32> = SIt::collect(stdlite::ops::Range { start: 0u32, end: 30 });
        let ct: CSet<u32> = (0..30).collect();
        assert_eq!(s.is_subset(&t), c.is_subset(&ct));
        assert_eq!(s.is_superset(&t), c.is_superset(&ct));
        assert_eq!(s.is_disjoint(&t), c.is_disjoint(&ct));
        assert!(s.clone() == s);
        let mut it = SInto::into_iter(s);
        let mut n = 0;
        while let SOption::Some(_) = SIt::next(&mut it) {
            n += 1;
        }
        assert_eq!(n, c.len());
    }
    let mut one: SSet<&str> = SSet::new();
    one.insert("q");
    assert_eq!(format!("{:?}", one), format!("{:?}", CSet::from(["q"])));
    steps
}

/// `(i, 3 * i)` for i in a..b.
struct PairIter(u32, u32);
impl SIt for PairIter {
    type Item = (u32, u32);
    fn next(&mut self) -> SOption<(u32, u32)> {
        if self.0 < self.1 {
            self.0 += 1;
            SOption::Some((self.0 - 1, (self.0 - 1) * 3))
        } else {
            SOption::None
        }
    }
    fn size_hint(&self) -> (usize, SOption<usize>) {
        let n = (self.1 - self.0) as usize;
        (n, SOption::Some(n))
    }
}
