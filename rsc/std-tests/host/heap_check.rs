// Host-only: G79's BinaryHeap (std/collections.rs) against alloc's:
// random runs of push, pop, peek, peek_mut (changed or not, PeekMut::pop),
// append, retain, extend (both of rebuild_tail's ways, and past 2048),
// From<Vec>, into_sorted_vec, drain, clear, the iterators and Debug.
// After each step the Vec's order must be alloc's element for element
// (by id: the keys repeat), and every comparison the same pair in the
// same order. Built and run by ../run.sh.
use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::BinaryHeap as CHeap;
use stdlite::collections::binary_heap::PeekMut as SPeekMut;
use stdlite::collections::BinaryHeap as SHeap;
use stdlite::iter::{DoubleEndedIterator as SDe, Extend as SExt, FromIterator as SFrom, IntoIterator as SInto, Iterator as SIt};
use stdlite::option::Option as SOption;
use stdlite::vec::Vec as SVec;

thread_local! {
    static LOG: RefCell<Vec<(u32, u32)>> = RefCell::new(Vec::new());
}

fn take_log() -> Vec<(u32, u32)> {
    LOG.with(|l| std::mem::take(&mut *l.borrow_mut()))
}

/// Ordered by `key` alone; every comparison logged by id.
#[derive(Clone, Copy, Debug)]
struct C {
    key: u32,
    id: u32,
}
impl PartialEq for C {
    fn eq(&self, o: &C) -> bool {
        self.key == o.key
    }
}
impl Eq for C {}
impl PartialOrd for C {
    fn partial_cmp(&self, o: &C) -> Option<Ordering> {
        LOG.with(|l| l.borrow_mut().push((self.id, o.id)));
        self.key.partial_cmp(&o.key)
    }
}
impl Ord for C {
    fn cmp(&self, o: &C) -> Ordering {
        LOG.with(|l| l.borrow_mut().push((self.id, o.id)));
        self.key.cmp(&o.key)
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

fn o<T>(x: SOption<T>) -> Option<T> {
    match x {
        SOption::Some(v) => Some(v),
        SOption::None => None,
    }
}

fn svec(v: &[C]) -> SVec<C> {
    let mut s = SVec::new();
    for &x in v {
        s.push(x);
    }
    s
}

fn ids(v: &[C]) -> Vec<u32> {
    v.iter().map(|c| c.id).collect()
}

struct Pair {
    s: SHeap<C>,
    c: CHeap<C>,
    next_id: u32,
}

impl Pair {
    fn same(&self, what: &str) {
        assert_eq!(ids(self.s.as_slice()), ids(self.c.as_slice()), "{} order", what);
        assert_eq!(self.s.len(), self.c.len());
        assert_eq!(self.s.is_empty(), self.c.is_empty());
    }
    fn fresh(&mut self, r: &mut Rng, keys: u64) -> C {
        self.next_id += 1;
        C { key: r.below(keys) as u32, id: self.next_id }
    }
    fn fresh_vec(&mut self, r: &mut Rng, keys: u64, n: usize) -> Vec<C> {
        (0..n).map(|_| self.fresh(r, keys)).collect()
    }
}

/// Run `a` on std-lite's heap and `b` on alloc's: the same results and
/// the same comparisons.
macro_rules! both {
    ($p:expr, $what:expr, |$s:ident| $a:expr, |$c:ident| $b:expr) => {{
        take_log();
        let x = {
            let $s = &mut $p.s;
            $a
        };
        let la = take_log();
        let y = {
            let $c = &mut $p.c;
            $b
        };
        let lb = take_log();
        assert_eq!(x, y, "{} result", $what);
        assert_eq!(la, lb, "{} comparisons", $what);
        $p.same($what);
    }};
}

fn run(seed: u64) -> usize {
    let mut r = Rng(seed);
    let keys = 1 + r.below(if seed % 4 == 0 { 3 } else { 1000 });
    let mut p = Pair { s: SHeap::new(), c: CHeap::new(), next_id: 0 };
    let mut n = 0;
    for _ in 0..300 {
        match r.below(16) {
            0..=4 => {
                let x = p.fresh(&mut r, keys);
                both!(p, "push", |s| s.push(x), |c| c.push(x));
            }
            5 | 6 => both!(p, "pop", |s| o(s.pop()).map(|x| x.id), |c| c.pop().map(|x| x.id)),
            7 => both!(p, "peek", |s| o(s.peek()).map(|x| x.id), |c| c.peek().map(|x| x.id)),
            8 => {
                // peek_mut: change the key, or only look, or pop through it
                let k = r.below(keys + 2) as u32;
                let how = r.below(3);
                both!(
                    p,
                    "peek_mut",
                    |s| o(s.peek_mut()).map(|mut m| match how {
                        0 => {
                            m.key = k;
                            m.id
                        }
                        1 => m.id,
                        _ => SPeekMut::pop(m).id,
                    }),
                    |c| c.peek_mut().map(|mut m| match how {
                        0 => {
                            m.key = k;
                            m.id
                        }
                        1 => m.id,
                        _ => std::collections::binary_heap::PeekMut::pop(m).id,
                    })
                );
            }
            9 => {
                let big = r.below(8) == 0;
                let len = r.below(if big { 3000 } else { 40 }) as usize;
                let v = p.fresh_vec(&mut r, keys, len);
                let mut a = SHeap::from(svec(&v));
                let mut b = CHeap::from(v.clone());
                take_log();
                both!(p, "append", |s| s.append(&mut a), |c| c.append(&mut b));
                assert!(a.is_empty() && b.is_empty());
            }
            10 => {
                let big = r.below(8) == 0;
                let len = r.below(if big { 3000 } else { 30 }) as usize;
                let v = p.fresh_vec(&mut r, keys, len);
                let w = v.clone();
                both!(p, "extend", |s| SExt::extend(s, svec(&v)), |c| c.extend(w));
            }
            11 => {
                let m = 2 + r.below(5) as u32;
                both!(p, "retain", |s| s.retain(|x| x.key % m != 0), |c| c.retain(|x| x.key % m != 0));
            }
            12 => {
                // a heap from a Vec, sorted
                let len = r.below(60) as usize;
                let v = p.fresh_vec(&mut r, keys, len);
                take_log();
                let a = SHeap::from(svec(&v));
                let la = take_log();
                let b = CHeap::from(v.clone());
                assert_eq!(la, take_log(), "from comparisons");
                assert_eq!(ids(a.as_slice()), ids(b.as_slice()), "from order");
                let sa = a.into_sorted_vec();
                let la = take_log();
                let sb = b.into_sorted_vec();
                assert_eq!(la, take_log(), "into_sorted_vec comparisons");
                assert_eq!(ids(sa.as_slice()), ids(&sb), "into_sorted_vec");
            }
            13 => {
                let a: Vec<u32> = {
                    let mut it = p.s.iter();
                    let mut v = Vec::new();
                    while let SOption::Some(x) = SDe::next_back(&mut it) {
                        v.push(x.id);
                    }
                    v
                };
                let b: Vec<u32> = p.c.iter().rev().map(|x| x.id).collect();
                assert_eq!(a, b);
                assert_eq!(format!("{:?}", p.s), format!("{:?}", p.c));
                assert_eq!(format!("{:?}", p.s.iter()), format!("{:?}", p.c.iter()));
                assert_eq!(format!("{:?}", o(p.s.peek_mut())), format!("{:?}", p.c.peek_mut()));
                take_log();
            }
            14 => {
                if r.below(4) == 0 {
                    let a: Vec<u32> = {
                        let mut d = p.s.drain();
                        let mut v = Vec::new();
                        if let SOption::Some(x) = SIt::next(&mut d) {
                            v.push(x.id);
                        }
                        v
                    };
                    let b: Vec<u32> = p.c.drain().take(1).map(|x| x.id).collect();
                    assert_eq!(a, b);
                    p.same("drain");
                } else if r.below(4) == 0 {
                    p.s.clear();
                    p.c.clear();
                    p.same("clear");
                }
            }
            _ => {
                // through a clone: into_iter both ways, into_vec
                let (a, b) = (p.s.clone(), p.c.clone());
                let mut it = SInto::into_iter(a);
                let mut x = Vec::new();
                if let SOption::Some(c) = SDe::next_back(&mut it) {
                    x.push(c.id);
                }
                assert_eq!(format!("{:?}", it), format!("{:?}", {
                    let mut i = b.clone().into_iter();
                    i.next_back();
                    i
                }));
                while let SOption::Some(c) = SIt::next(&mut it) {
                    x.push(c.id);
                }
                let mut y: Vec<u32> = b.clone().into_iter().rev().take(1).map(|c| c.id).collect();
                y.extend(b.clone().into_iter().map(|c| c.id).take(b.len().saturating_sub(1)));
                assert_eq!(x, y);
                let v: Vec<C> = b.into_vec();
                assert_eq!(ids(p.s.clone().into_vec().as_slice()), ids(&v));
                take_log();
            }
        }
        n += 1;
    }
    // FromIterator and Vec::from
    let v = p.fresh_vec(&mut r, keys, 50);
    take_log();
    let a: SHeap<C> = SFrom::from_iter(svec(&v));
    let la = take_log();
    let b: CHeap<C> = v.iter().copied().collect();
    assert_eq!(la, take_log());
    let av: SVec<C> = SVec::from(a);
    assert_eq!(ids(av.as_slice()), ids(&Vec::from(b)));
    n + 1
}

fn main() {
    let mut n = 0;
    for seed in 0..120 {
        n += run(seed);
    }
    println!("heap_check: {} cases", n);
}
