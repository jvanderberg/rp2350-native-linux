// Host-only: G63's RangeFrom, RangeTo, RangeFull and RangeToInclusive and
// G71's Bound, RangeBounds and Vec::drain (std/iter.rs, std/vec.rs)
// against core's and alloc's, by path: drain over every pair of bounds
// (its items from both ends, taken in part, the drops in order, the Vec
// after, the panic messages), RangeFrom's items and overflow panics,
// contains, Debug and slice `get` (Hash: hash_check). Built and run by ../run.sh.
use std::cell::RefCell;
use std::ops::Bound as CB;
use stdlite::iter::{Bound as SB, DoubleEndedIterator as SDe, Iterator as SIter, RangeBounds as SRB};
use stdlite::iter::{Range as SRange, RangeFrom as SFrom, RangeFull as SFull, RangeInclusive as SIncl, RangeTo as STo, RangeToInclusive as SToI};
use stdlite::option::Option as SOption;
use stdlite::slice::SliceExt;
use stdlite::vec::Vec as SVec;

fn o<T>(x: SOption<T>) -> Option<T> {
    match x {
        SOption::Some(v) => Some(v),
        SOption::None => None,
    }
}

fn panic_msg<R>(f: impl FnOnce() -> R) -> Option<String> {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(_) => None,
        Err(e) => Some(match e.downcast::<String>() {
            Ok(s) => *s,
            Err(e) => e.downcast::<&str>().map(|s| s.to_string()).unwrap_or_default(),
        }),
    }
}

/// Logs its drop.
struct D<'a>(u32, &'a RefCell<Vec<u32>>);
impl Drop for D<'_> {
    fn drop(&mut self) {
        self.1.borrow_mut().push(self.0);
    }
}

fn sb(b: CB<usize>) -> SB<usize> {
    match b {
        CB::Included(x) => SB::Included(x),
        CB::Excluded(x) => SB::Excluded(x),
        CB::Unbounded => SB::Unbounded,
    }
}

/// Drain `(lo, hi)` from `0..len`, taking `take` items by `sched`, in
/// both; the items, drops, Vec and panic must match.
fn drain_case(len: u32, lo: CB<usize>, hi: CB<usize>, take: usize, sched: u32) {
    let la = RefCell::new(Vec::new());
    let lb = RefCell::new(Vec::new());
    let mut a: SVec<D> = SVec::new();
    let mut b: Vec<D> = Vec::new();
    for i in 0..len {
        a.push(D(i, &la));
        b.push(D(i, &lb));
    }
    let (sl, sh) = (sb(lo), sb(hi));
    let ta = panic_msg(|| {
        let mut d = a.drain((sl, sh));
        let mut got = Vec::new();
        for k in 0..take {
            let x = if (sched >> k) & 1 == 1 { d.next_back() } else { d.next() };
            match o(x) {
                Some(x) => got.push(x.0),
                None => break,
            }
        }
        (got, d.as_slice().iter().map(|x| x.0).collect::<Vec<_>>())
    });
    let tb = panic_msg(|| {
        let mut d = b.drain((lo, hi));
        let mut got = Vec::new();
        for k in 0..take {
            let x = if (sched >> k) & 1 == 1 { d.next_back() } else { d.next() };
            match x {
                Some(x) => got.push(x.0),
                None => break,
            }
        }
        (got, d.as_slice().iter().map(|x| x.0).collect::<Vec<_>>())
    });
    assert_eq!(ta, tb, "drain panic {} {:?} {:?}", len, lo, hi);
    let ra: Vec<u32> = (0..a.len()).map(|i| a[i].0).collect();
    let rb: Vec<u32> = b.iter().map(|x| x.0).collect();
    assert_eq!((ra, a.len()), (rb, b.len()), "drain rest {} {:?} {:?} {}", len, lo, hi, take);
    assert_eq!(*la.borrow(), *lb.borrow(), "drain drops {} {:?} {:?} {} {:x}", len, lo, hi, take, sched);
    drop(a);
    drop(b);
    assert_eq!(*la.borrow(), *lb.borrow());
}

fn drains() -> usize {
    let mut n = 0;
    for len in 0..6u32 {
        let mut vals: Vec<usize> = (0..=len as usize + 1).collect();
        vals.push(usize::MAX);
        let mut bounds = vec![CB::Unbounded];
        for &v in &vals {
            bounds.push(CB::Included(v));
            bounds.push(CB::Excluded(v));
        }
        for &lo in &bounds {
            for &hi in &bounds {
                for (take, sched) in [(0, 0), (1, 0), (2, 1), (9, 0), (9, 0x1ff), (3, 0b101)] {
                    drain_case(len, lo, hi, take, sched);
                    n += 1;
                }
            }
        }
    }
    // the range forms by value
    let mut a: SVec<u8> = SVec::new();
    for i in 0..6 {
        a.push(i);
    }
    let x: Vec<u8> = { let d = a.drain(SRange { start: 1, end: 3 }); let mut v = Vec::new(); let mut d = d; while let SOption::Some(x) = d.next() { v.push(x) } v };
    assert_eq!(x, [1, 2]);
    let x = a.drain(SFrom { start: 2 }).count();
    assert_eq!((x, a.len()), (2, 2));
    let x = a.drain(STo { end: 1 }).count();
    assert_eq!((x, a.len()), (1, 1));
    a.push(9);
    let x = a.drain(SToI { end: 0 }).count();
    assert_eq!((x, a.len(), a[0]), (1, 1, 9));
    let x = a.drain(SFull).count();
    assert_eq!((x, a.len()), (1, 0));
    let mut a: SVec<u8> = SVec::new();
    a.push(1);
    a.push(2);
    let d = a.drain(SIncl::new(0, 0));
    assert_eq!(format!("{:?}", d), format!("{:?}", vec![1u8, 2].drain(0..=0)));
    n + 1
}

fn froms() -> usize {
    let mut n = 0;
    // items and nth, then the overflow panic at the type's end
    let mut a = SFrom { start: 250u8 };
    let mut b = 250u8..;
    for k in 0..8 {
        let x = panic_msg(|| if k % 3 == 0 { o(a.nth(1)) } else { o(a.next()) });
        let y = panic_msg(|| if k % 3 == 0 { b.nth(1) } else { b.next() });
        assert_eq!(x, y, "RangeFrom u8 {}", k);
        n += 1;
    }
    let mut a = SFrom { start: 120i8 };
    let mut b = 120i8..;
    for k in 0..10 {
        let x = panic_msg(|| o(a.next()));
        let y = panic_msg(|| b.next());
        assert_eq!(x, y, "RangeFrom i8 {}", k);
        n += 1;
    }
    let mut a = SFrom { start: -3i64 };
    let mut b = -3i64..;
    for k in 0..6usize {
        assert_eq!(o(a.nth(k)), b.nth(k));
        n += 1;
    }
    let a = SFrom { start: u64::MAX - 2 };
    let x = panic_msg(|| { let mut a = a.clone(); o(a.nth(2)) });
    let y = panic_msg(|| (u64::MAX - 2..).nth(2));
    assert_eq!(x, y);
    let x = panic_msg(|| { let mut a = a.clone(); o(a.nth(3)) });
    let y = panic_msg(|| (u64::MAX - 2..).nth(3));
    assert_eq!(x, y);
    let (l, h) = SIter::size_hint(&SFrom { start: 0u32 });
    assert_eq!((l, o(h)), (0u32..).size_hint());
    n + 3
}

fn misc() -> usize {
    let mut n = 0;
    for x in [-2i32, 0, 1, 3, 5, 7] {
        for e in [-1i32, 0, 3, 6] {
            assert_eq!(SFrom { start: e }.contains(&x), (e..).contains(&x));
            assert_eq!(STo { end: e }.contains(&x), (..e).contains(&x));
            assert_eq!(SToI { end: e }.contains(&x), (..=e).contains(&x));
            assert_eq!(SRB::contains(&SRange { start: e, end: 4 }, &x), (e..4).contains(&x));
            assert_eq!(SRB::contains(&SIncl::new(e, 4), &x), (e..=4).contains(&x));
            assert_eq!(SRB::<i32>::contains(&SFull, &x), std::ops::RangeBounds::<i32>::contains(&(..), &x));
            assert_eq!(SRB::contains(&(SB::Excluded(e), SB::Included(4)), &x), std::ops::RangeBounds::contains(&(CB::Excluded(e), CB::Included(4)), &x));
            n += 7;
        }
    }
    // an exhausted RangeInclusive: its end excluded
    let mut r = SIncl::new(1, 1);
    let mut c = 1..=1;
    o(SIter::next(&mut r));
    c.next();
    assert_eq!(SRB::contains(&r, &1), c.contains(&1));
    assert_eq!(format!("{:?}", SRB::end_bound(&r)), format!("{:?}", std::ops::RangeBounds::end_bound(&c)));
    // Debug
    assert_eq!(format!("{:?}", SFrom { start: 3 }), format!("{:?}", 3..));
    assert_eq!(format!("{:?}", STo { end: -3 }), format!("{:?}", ..-3));
    assert_eq!(format!("{:?}", SFull), format!("{:?}", ..));
    assert_eq!(format!("{:?}", SToI { end: 'x' }), format!("{:?}", ..='x'));
    for (a, b) in [(SB::Included(1), CB::Included(1)), (SB::Excluded(2), CB::Excluded(2)), (SB::Unbounded, CB::Unbounded)] {
        assert_eq!(format!("{:?}", a), format!("{:?}", b));
        assert_eq!(format!("{:?}", a.map(|x| x * 10)), format!("{:?}", b.map(|x| x * 10)));
        assert_eq!(format!("{:?}", a.as_ref().cloned()), format!("{:?}", b.as_ref().cloned()));
        n += 3;
    }
    // slice get by the new ranges
    let v = [1, 2, 3, 4];
    for k in 0..7usize {
        assert_eq!(o(SliceExt::get(&v[..], SFrom { start: k })), v.get(k..));
        assert_eq!(o(SliceExt::get(&v[..], STo { end: k })), v.get(..k));
        assert_eq!(o(SliceExt::get(&v[..], SToI { end: k })), v.get(..=k));
        n += 3;
    }
    assert_eq!(o(SliceExt::get(&v[..], SToI { end: usize::MAX })), v.get(..=usize::MAX));
    assert_eq!(o(SliceExt::get(&v[..], SFull)), v.get(..));
    n + 6
}

fn main() {
    std::panic::set_hook(Box::new(|_| {}));
    let n = drains() + froms() + misc();
    println!("range_check: {} cases", n);
}
