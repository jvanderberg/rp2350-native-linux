// Host-only: std-lite's RangeInclusive (3.7) against core's `a..=b`, by
// path: every schedule of next, next_back, nth and nth_back over small
// ranges of each width, with size_hint, is_empty, contains, Debug and ==
// after each step, and the ends of u64/i64/usize. Built and run by
// ../run.sh.

use stdlite::iter::{DoubleEndedIterator as SDe, ExactSizeIterator as SEs, Iterator as SIter, RangeInclusive as SRi, Step};
use stdlite::option::Option as SOption;
use std::fmt::Debug;
use std::ops::RangeInclusive;

fn o<T>(x: SOption<T>) -> Option<T> {
    match x {
        SOption::Some(v) => Some(v),
        SOption::None => None,
    }
}

fn state<A: Step + Debug + Copy>(s: &SRi<A>, c: &RangeInclusive<A>, probe: &[A], cprobe: &[A]) -> (String, bool, (usize, Option<usize>), Vec<bool>)
where
    RangeInclusive<A>: Iterator,
{
    let (lo, hi) = SIter::size_hint(s);
    let a = (format!("{:?}", s), s.is_empty(), (lo, o(hi)), probe.iter().map(|p| s.contains(p)).collect::<Vec<_>>());
    let b = (format!("{:?}", c), c.is_empty(), c.size_hint(), cprobe.iter().map(|p| c.contains(p)).collect::<Vec<_>>());
    assert_eq!(a, b);
    a
}

/// `ops`: 4 steps of 2 bits each: 0 next, 1 next_back, 2 nth(k), 3 nth_back(k),
/// with k from `ks`.
fn run<A: Step + Debug + Copy + PartialEq + Ord>(lo: A, hi: A, probe: &[A], n: &mut usize)
where
    RangeInclusive<A>: DoubleEndedIterator<Item = A>,
    std::ops::Range<A>: DoubleEndedIterator<Item = A>,
{
    // G106: Range's count, last, min, max and nth through advance_by
    for d in 0..3 {
        let mut s = stdlite::iter::Range { start: lo, end: hi };
        let mut c = lo..hi;
        for _ in 0..d {
            assert_eq!(o(s.next()), c.next());
        }
        assert_eq!(SIter::count(s.clone()), c.clone().count());
        assert_eq!(o(SIter::last(s.clone())), c.clone().last());
        assert_eq!(o(SIter::min(s.clone())), c.clone().min());
        assert_eq!(o(SIter::max(s.clone())), c.clone().max());
        for k in 0..4 {
            let mut s2 = s.clone();
            let mut c2 = c.clone();
            let mut sc = SIter::chain(s2.clone(), stdlite::iter::Range { start: lo, end: hi });
            let mut cc = c2.clone().chain(lo..hi);
            assert_eq!(o(SIter::nth(&mut sc, k)), cc.nth(k));
            assert_eq!(o(SIter::next(&mut sc)), cc.next());
            assert_eq!(o(SDe::nth_back(&mut s2, k)), c2.nth_back(k));
            assert_eq!(o(SIter::next(&mut s2)), c2.next());
            *n += 1;
        }
    }
    for ops in 0..256u32 {
        for ks in 0..4u32 {
            let mut s = SRi::new(lo, hi);
            let mut c = lo..=hi;
            state(&s, &c, probe, probe);
            for k in 0..4 {
                let op = (ops >> (2 * k)) & 3;
                let m = ((ks + k) % 4) as usize;
                let (a, b) = match op {
                    0 => (o(s.next()), c.next()),
                    1 => (o(s.next_back()), c.next_back()),
                    2 => (o(s.nth(m)), c.nth(m)),
                    _ => (o(s.nth_back(m)), c.nth_back(m)),
                };
                assert_eq!(a, b, "{:?}..={:?} ops {:x} ks {} step {}", lo, hi, ops, ks, k);
                state(&s, &c, probe, probe);
                assert_eq!(s.clone() == SRi::new(*s.start(), *s.end()), c.clone() == RangeInclusive::new(*c.start(), *c.end()));
                // G106: count, last, min, max (O(1)), on the stepped range
                assert_eq!(SIter::count(s.clone()), c.clone().count());
                assert_eq!(o(SIter::last(s.clone())), c.clone().last());
                assert_eq!(o(SIter::min(s.clone())), c.clone().min());
                assert_eq!(o(SIter::max(s.clone())), c.clone().max());
                *n += 1;
            }
            let rest: Vec<A> = {
                let mut v = Vec::new();
                while let SOption::Some(x) = s.next() {
                    v.push(x);
                }
                v
            };
            assert_eq!(rest, c.collect::<Vec<_>>());
        }
    }
}

fn main() {
    let mut n = 0;
    for lo in -2i8..=2 {
        for hi in -3i8..=3 {
            run(lo, hi, &[-4, -2, -1, 0, 1, 2, 3, 4], &mut n);
        }
    }
    for lo in 0u8..=3 {
        for hi in 0u8..=4 {
            run(lo, hi, &[0, 1, 2, 3, 4, 5], &mut n);
        }
    }
    run(250u8, 255, &[249, 250, 255], &mut n);
    run(-128i8, -125, &[-128, -126, -124], &mut n);
    run(u64::MAX - 2, u64::MAX, &[0, u64::MAX - 3, u64::MAX], &mut n);
    run(i64::MIN, i64::MIN + 2, &[i64::MIN, 0], &mut n);
    run(usize::MAX - 2, usize::MAX, &[usize::MAX], &mut n);
    run(5u32, 9, &[4, 5, 9, 10], &mut n);
    // size_hint past usize, and len for the ExactSize types
    let (lo, hi) = SIter::size_hint(&SRi::new(0u64, u64::MAX));
    assert_eq!((lo, o(hi)), (0u64..=u64::MAX).size_hint());
    let (lo, hi) = SIter::size_hint(&SRi::new(0usize, usize::MAX));
    assert_eq!((lo, o(hi)), (0usize..=usize::MAX).size_hint());
    let (lo, hi) = SIter::size_hint(&SRi::new(1usize, usize::MAX));
    assert_eq!((lo, o(hi)), (1usize..=usize::MAX).size_hint());
    assert_eq!(SEs::len(&SRi::new(0u8, 255)), (0u8..=255).len());
    assert_eq!(SEs::len(&SRi::new(-128i8, 127)), (-128i8..=127).len());
    assert_eq!(SEs::len(&SRi::new(0u16, 65535)), (0u16..=65535).len());
    assert_eq!(SEs::len(&SRi::new(3i16, 1)), (3i16..=1).len());
    assert_eq!(SRi::new(1, 4).into_inner(), (1..=4).into_inner());
    // the sum and count through fold
    assert_eq!(SIter::sum::<u32>(SRi::new(1u32, 100)), (1u32..=100).sum::<u32>());
    assert_eq!(SIter::count(SRi::new(7u16, 3)), (7u16..=3).count());
    // G106: these are O(1), as core's (G106's repro would hang)
    assert_eq!(SIter::count(SRi::new(2usize, 3867725210)), (2usize..=3867725210).count());
    assert_eq!(SIter::count(stdlite::iter::Range { start: 0u64, end: 1 << 40 }), (0u64..1 << 40).count());
    assert_eq!(o(SIter::last(SRi::new(-5i64, i64::MAX))), (-5i64..=i64::MAX).last());
    assert_eq!(o(SIter::max(stdlite::iter::Range { start: 0u32, end: u32::MAX })), (0u32..u32::MAX).max());
    let mut sc = SIter::chain(stdlite::iter::Range { start: 0u64, end: 1 << 50 }, stdlite::iter::Range { start: 7u64, end: 9 });
    assert_eq!(o(SIter::nth(&mut sc, 1 << 50)), (0u64..1 << 50).chain(7..9).nth(1 << 50));
    println!("range_incl_check: {} cases", n);
}
