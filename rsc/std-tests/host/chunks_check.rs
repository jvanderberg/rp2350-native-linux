// Host-only: G60's chunks, chunks_mut, chunks_exact (and remainder),
// rchunks and windows against core's, by path: every schedule of next,
// next_back, nth and nth_back over slices of 0 to 9 items and sizes 1 to
// 10, with size_hint after each step and count, last and the rest at the
// end; chunks_mut's chunks written through; is_sorted's `<=` calls logged
// against core's. Built and run by ../run.sh.

use std::cell::RefCell;
use stdlite::iter::{DoubleEndedIterator as SDe, Iterator as SIter};
use stdlite::option::Option as SOption;
use stdlite::slice::{SliceExt, SlicePartialOrdExt};

fn o<T>(x: SOption<T>) -> Option<T> {
    match x {
        SOption::Some(v) => Some(v),
        SOption::None => None,
    }
}

/// Steps 2 bits each: 0 next, 1 next_back, 2 nth(k), 3 nth_back(k).
fn drive<'a, A, B>(mut a: A, mut b: B, ops: u32, ks: u32, what: &str) -> usize
where
    A: SDe<Item = &'a [u32]> + Clone,
    B: DoubleEndedIterator<Item = &'a [u32]> + Clone,
{
    let mut n = 0;
    for step in 0..4 {
        let k = ((ks + step) % 4) as usize;
        let (x, y) = match (ops >> (2 * step)) & 3 {
            0 => (o(a.next()), b.next()),
            1 => (o(a.next_back()), b.next_back()),
            2 => (o(a.nth(k)), b.nth(k)),
            _ => (o(a.nth_back(k)), b.nth_back(k)),
        };
        assert_eq!(x, y, "{} ops {:x} ks {} step {}", what, ops, ks, step);
        let (lo, hi) = SIter::size_hint(&a);
        assert_eq!((lo, o(hi)), b.size_hint(), "{} hint", what);
        n += 1;
    }
    assert_eq!(SIter::count(a.clone()), b.clone().count(), "{} count", what);
    assert_eq!(o(SIter::last(a.clone())), b.clone().last(), "{} last", what);
    let mut rest = Vec::new();
    while let SOption::Some(x) = a.next() {
        rest.push(x);
    }
    assert_eq!(rest, b.collect::<Vec<_>>(), "{} rest", what);
    n
}

thread_local! {
    static CMPS: RefCell<Vec<(u32, u32)>> = RefCell::new(Vec::new());
}

/// A key whose `<=` (partial_cmp) is logged.
#[derive(PartialEq)]
struct L(u32, u32);
impl PartialOrd for L {
    fn partial_cmp(&self, other: &L) -> Option<std::cmp::Ordering> {
        CMPS.with(|c| c.borrow_mut().push((self.1, other.1)));
        self.0.partial_cmp(&other.0)
    }
}
fn take_cmps() -> Vec<(u32, u32)> {
    CMPS.with(|c| std::mem::take(&mut *c.borrow_mut()))
}

fn main() {
    let mut n = 0;
    for len in 0..10u32 {
        let v: Vec<u32> = (0..len).collect();
        let s = &v[..];
        for size in 1..11usize {
            for ops in 0..256u32 {
                for ks in 0..4u32 {
                    n += drive(SliceExt::chunks(s, size), s.chunks(size), ops, ks, "chunks");
                    n += drive(SliceExt::rchunks(s, size), s.rchunks(size), ops, ks, "rchunks");
                    n += drive(SliceExt::windows(s, size), s.windows(size), ops, ks, "windows");
                    let a = SliceExt::chunks_exact(s, size);
                    let b = s.chunks_exact(size);
                    assert_eq!(a.remainder(), b.remainder());
                    n += drive(a, b, ops, ks, "chunks_exact");
                }
            }
            // chunks_mut: the same chunks, both ends, each written through
            for ops in 0..256u32 {
                let mut x = v.clone();
                let mut y = v.clone();
                {
                    let mut a = SliceExt::chunks_mut(&mut x[..], size);
                    let mut b = y.chunks_mut(size);
                    for step in 0..4u32 {
                        let k = (step % 3) as usize;
                        let (p, q) = match (ops >> (2 * step)) & 3 {
                            0 => (o(a.next()), b.next()),
                            1 => (o(a.next_back()), b.next_back()),
                            2 => (o(a.nth(k)), b.nth(k)),
                            _ => (o(a.nth_back(k)), b.nth_back(k)),
                        };
                        assert_eq!(p.as_deref(), q.as_deref(), "chunks_mut ops {:x}", ops);
                        if let (Some(p), Some(q)) = (p, q) {
                            for e in p.iter_mut() {
                                *e += 100 * (step + 1);
                            }
                            for e in q.iter_mut() {
                                *e += 100 * (step + 1);
                            }
                        }
                        let (lo, hi) = SIter::size_hint(&a);
                        assert_eq!((lo, o(hi)), b.size_hint());
                    }
                    assert_eq!(o(SIter::last(a)).map(|c| c.to_vec()), b.last().map(|c| c.to_vec()));
                }
                assert_eq!(x, y);
                n += 1;
            }
        }
    }
    // is_sorted: core's `<=` calls, around the 33-item chunks
    let mut r: u64 = 3;
    for len in 0..80u32 {
        for round in 0..6 {
            let vals: Vec<u32> = (0..len)
                .map(|i| {
                    r = r.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                    if round < 3 && (r >> 60) != 0 { i } else { (r >> 40) as u32 % 50 }
                })
                .collect();
            let a: Vec<L> = vals.iter().enumerate().map(|(i, &x)| L(x, i as u32)).collect();
            let got = SlicePartialOrdExt::is_sorted(&a[..]);
            let ga = take_cmps();
            let want = a.is_sorted();
            let gb = take_cmps();
            assert_eq!((got, &ga), (want, &gb), "is_sorted len {}", len);
            n += 1;
        }
    }
    println!("chunks_check: {} cases", n);
}
