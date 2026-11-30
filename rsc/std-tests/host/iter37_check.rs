// Host-only: 3.7's Iterator::inspect, Option's iter/IntoIterator,
// Result::iter, the new Option and Result methods, and Vec's extend_one
// and extend_reserve, against core's and alloc's, by path. Built and run
// by ../run.sh.

use stdlite::iter::{DoubleEndedIterator as SDe, ExactSizeIterator as SEs, Extend as SExtend, FromIterator as SFromIter, IntoIterator as SInto, Iterator as SIter};
use stdlite::option::Option as SOption;
use stdlite::result::Result as SResult;

fn o<T>(x: SOption<T>) -> Option<T> {
    match x {
        SOption::Some(v) => Some(v),
        SOption::None => None,
    }
}

fn so_<T>(x: Option<T>) -> SOption<T> {
    so(x)
}

fn so<T>(x: Option<T>) -> SOption<T> {
    match x {
        Some(v) => SOption::Some(v),
        None => SOption::None,
    }
}

fn sr<T, E>(x: Result<T, E>) -> SResult<T, E> {
    match x {
        Ok(v) => SResult::Ok(v),
        Err(e) => SResult::Err(e),
    }
}

fn r<T, E>(x: SResult<T, E>) -> Result<T, E> {
    match x {
        SResult::Ok(v) => Ok(v),
        SResult::Err(e) => Err(e),
    }
}

/// Bit k of `sched` (mod 16): 1 = next_back, 2 (bit k+16) = size_hint
/// first; the items and the inspect log in order.
fn drain_s<I: SDe + SEs>(mut it: I, sched: u32) -> Vec<(Option<I::Item>, (usize, Option<usize>), usize)> {
    let mut v = Vec::new();
    for k in 0..12 {
        let x = if (sched >> (k % 16)) & 1 == 1 { it.next_back() } else { it.next() };
        let (lo, hi) = SIter::size_hint(&it);
        v.push((o(x), (lo, o(hi)), SEs::len(&it)));
    }
    v
}

fn drain_c<I: DoubleEndedIterator + ExactSizeIterator>(mut it: I, sched: u32) -> Vec<(Option<I::Item>, (usize, Option<usize>), usize)> {
    let mut v = Vec::new();
    for k in 0..12 {
        let x = if (sched >> (k % 16)) & 1 == 1 { it.next_back() } else { it.next() };
        v.push((x, it.size_hint(), it.len()));
    }
    v
}

fn main() {
    let mut n = 0;
    let data: Vec<i32> = (0..9).map(|x| x * 7 % 5).collect();
    let mut sv = stdlite::vec::Vec::new();
    for x in &data {
        sv.push(*x);
    }
    for len in 0..data.len() {
        for sched in [0u32, 0xffff, 0x5555, 0xaaaa, 0x3333, 0x0f0f, 0x1234] {
            let mut la = Vec::new();
            let a = drain_s(SIter::inspect(stdlite::slice::SliceExt::iter(&sv.as_slice()[..len]), |x: &&i32| la.push(**x)), sched);
            let mut lb = Vec::new();
            let b = drain_c(data[..len].iter().inspect(|x| lb.push(**x)), sched);
            assert_eq!((a, &la), (b, &lb), "inspect {} {:x}", len, sched);
            // fold (count, sum, for_each) and nth
            let mut la = Vec::new();
            let ca = SIter::count(SIter::inspect(stdlite::slice::SliceExt::iter(&sv.as_slice()[..len]), |x: &&i32| la.push(**x)));
            let mut lb = Vec::new();
            let cb = data[..len].iter().inspect(|x| lb.push(**x)).count();
            assert_eq!((ca, &la), (cb, &lb));
            let k = (sched as usize) % 4;
            let mut la = Vec::new();
            let na = o(SIter::nth(&mut SIter::inspect(stdlite::slice::SliceExt::iter(&sv.as_slice()[..len]), |x: &&i32| la.push(**x)), k)).copied();
            let mut lb = Vec::new();
            let nb = data[..len].iter().inspect(|x| lb.push(**x)).nth(k).copied();
            assert_eq!((na, &la), (nb, &lb), "inspect nth {} {}", len, k);
            n += 3;
        }
    }
    // Option: iter, IntoIterator (by value and by reference), the methods
    for x in [None, Some(0u32), Some(3), Some(7)] {
        let s = so(x);
        for sched in [0u32, 0xffff, 0x5555] {
            assert_eq!(drain_s(s.iter(), sched), drain_c(x.iter(), sched));
            assert_eq!(drain_s(SInto::into_iter(s), sched), drain_c(x.into_iter(), sched));
            assert_eq!(drain_s(SInto::into_iter(&s), sched), drain_c((&x).into_iter(), sched));
            let (mut ms, mut mx) = (s, x);
            assert_eq!(drain_s(SInto::into_iter(&mut ms), sched).len(), drain_c((&mut mx).into_iter(), sched).len());
            let mut im = SInto::into_iter(&mut ms);
            while let SOption::Some(v) = SIter::next(&mut im) {
                *v += 1;
            }
            for v in &mut mx {
                *v += 1;
            }
            if let SOption::Some(v) = SIter::next(&mut ms.iter_mut()) {
                *v *= 3;
            }
            if let Some(v) = mx.iter_mut().next() {
                *v *= 3;
            }
            assert_eq!(o(ms), mx);
            n += 4;
        }
        assert_eq!(s.map_or(9, |v| v * 2), x.map_or(9, |v| v * 2));
        assert_eq!(s.map_or_else(|| 9, |v| v + 1), x.map_or_else(|| 9, |v| v + 1));
        for t in 0..5 {
            let mut ca = Vec::new();
            let mut cb = Vec::new();
            assert_eq!(o(s.filter(|v| { ca.push(*v); *v > t })), x.filter(|v| { cb.push(*v); *v > t }));
            assert_eq!(ca, cb);
            assert_eq!(s.is_some_and(|v| v == t), x.is_some_and(|v| v == t));
            for y in [None, Some('q')] {
                assert_eq!(o(s.zip(so(y))), x.zip(y));
            }
            let mut ma = s;
            let mut mb = x;
            let mut calls = (0, 0);
            *ma.get_or_insert_with(|| { calls.0 += 1; t }) += 1;
            *mb.get_or_insert_with(|| { calls.1 += 1; t }) += 1;
            assert_eq!((o(ma), calls.0), (mb, calls.1));
            n += 5;
        }
        // Vec extend from Option, then extend_one/extend_reserve: lengths
        // and capacities as alloc's (extend_reserve is reserve, extend_one
        // push)
        for start in 0..6usize {
            for add in 0..10usize {
                let mut a = stdlite::vec::Vec::new();
                let mut b = Vec::new();
                for i in 0..start {
                    a.push(i as u32);
                    b.push(i as u32);
                }
                SExtend::extend(&mut a, s);
                b.extend(x);
                assert_eq!((a.len(), a.capacity()), (b.len(), b.capacity()), "extend opt");
                SExtend::<u32>::extend_reserve(&mut a, add);
                b.reserve(add);
                assert_eq!((a.len(), a.capacity()), (b.len(), b.capacity()), "extend_reserve");
                for i in 0..add + 3 {
                    SExtend::extend_one(&mut a, i as u32);
                    b.push(i as u32);
                    assert_eq!((a.len(), a.capacity()), (b.len(), b.capacity()), "extend_one");
                }
                assert_eq!(a.as_slice(), &b[..]);
                n += 1;
            }
        }
    }
    // Result: iter and the methods
    for x in [Ok(4i32), Ok(-1), Err(2u8), Err(0)] {
        let s = sr(x);
        assert_eq!(drain_s(s.iter(), 0), drain_c(x.iter(), 0));
        assert_eq!(drain_s(s.iter(), 0xffff), drain_c(x.iter(), 0xffff));
        assert_eq!(drain_s(SInto::into_iter(s), 0), drain_c(x.into_iter(), 0));
        assert_eq!(drain_s(SInto::into_iter(&s), 0xffff), drain_c((&x).into_iter(), 0xffff));
        let (mut ms, mut mx) = (s, x);
        let mut im = SInto::into_iter(&mut ms);
            while let SOption::Some(v) = SIter::next(&mut im) {
            *v += 3;
        }
        for v in &mut mx {
            *v += 3;
        }
        if let SOption::Some(v) = SIter::next(&mut ms.iter_mut()) {
            *v *= 2;
        }
        if let Some(v) = mx.iter_mut().next() {
            *v *= 2;
        }
        assert_eq!(r(ms), mx);
        assert_eq!(s.map_or(9, |v| v * 2), x.map_or(9, |v| v * 2));
        assert_eq!(s.unwrap_or_else(|e| e as i32 * 10), x.unwrap_or_else(|e| e as i32 * 10));
        assert_eq!(r(s.and_then(|v| if v > 0 { SResult::Ok(v as i64) } else { SResult::Err(7u8) })), x.and_then(|v| if v > 0 { Ok(v as i64) } else { Err(7u8) }));
        assert_eq!(r(s.or_else(|e| if e > 0 { SResult::Ok(e as i32) } else { SResult::Err("zero") })), x.or_else(|e| if e > 0 { Ok(e as i32) } else { Err("zero") }));
        n += 6;
    }
    // G43: once, repeat, empty against core's
    for sched in [0u32, 0xffff, 0x5555] {
        assert_eq!(drain_s(stdlite::iter::once(5u8), sched), drain_c(std::iter::once(5u8), sched));
        assert_eq!(drain_s(stdlite::iter::empty::<u8>(), sched), drain_c(std::iter::empty::<u8>(), sched));
        n += 2;
    }
    let mut ra = stdlite::iter::repeat(3u16);
    let mut rb = std::iter::repeat(3u16);
    for k in 0..5 {
        assert_eq!((o(ra.next()), o(ra.nth(k * 1000)), o(SDe::next_back(&mut ra))), (rb.next(), rb.nth(k * 1000), rb.next_back()));
        let (lo, hi) = SIter::size_hint(&ra);
        assert_eq!((lo, o(hi)), rb.size_hint());
        n += 1;
    }
    for len in 0..9usize {
        let a: stdlite::vec::Vec<u32> = SIter::collect(SIter::take(stdlite::iter::repeat(9u32), len));
        let b: Vec<u32> = std::iter::repeat(9u32).take(len).collect();
        assert_eq!((a.as_slice(), a.capacity()), (&b[..], b.capacity()));
        let mut a = stdlite::vec::Vec::new();
        SExtend::extend(&mut a, stdlite::iter::once(1u32));
        let mut b = Vec::new();
        b.extend(std::iter::once(1u32));
        assert_eq!((a.len(), a.capacity()), (b.len(), b.capacity()));
        n += 2;
    }
    // G53: collect into Result and Option against core's: the value or the
    // first error, how many items were pulled, the Vec's capacity
    for len in 0..7usize {
        for bad in 0..len + 1 {
            let items: Vec<Result<u32, u8>> = (0..len).map(|i| if i == bad { Err(i as u8) } else { Ok(i as u32) }).collect();
            let mut sv = stdlite::vec::Vec::new();
            for x in &items {
                sv.push(match x {
                    Ok(v) => SResult::Ok(*v),
                    Err(e) => SResult::Err(*e),
                });
            }
            let mut pa = 0;
            // (from slices: core's in-place collect from a vec::IntoIter,
            // which std-lite doesn't do, would change the capacity)
            let a: SResult<stdlite::vec::Vec<u32>, u8> =
                SFromIter::from_iter(SIter::inspect(SIter::cloned(stdlite::slice::SliceExt::iter(sv.as_slice())), |_: &SResult<u32, u8>| pa += 1));
            let mut pb = 0;
            let b: Result<Vec<u32>, u8> = items.iter().cloned().inspect(|_| pb += 1).collect();
            let a = match a {
                SResult::Ok(v) => Ok((v.as_slice().to_vec(), v.capacity())),
                SResult::Err(e) => Err(e),
            };
            let b = b.map(|v| (v.clone(), v.capacity()));
            assert_eq!((a, pa), (b, pb), "collect Result {} {}", len, bad);
            let oi: Vec<Option<u32>> = items.iter().map(|x| x.ok()).collect();
            let mut so = stdlite::vec::Vec::new();
            for x in &oi {
                so.push(so_(*x));
            }
            let a: SOption<stdlite::vec::Vec<u32>> = SFromIter::from_iter(SIter::copied(stdlite::slice::SliceExt::iter(so.as_slice())));
            let b: Option<Vec<u32>> = oi.iter().copied().collect();
            assert_eq!(o(a).map(|v| (v.as_slice().to_vec(), v.capacity())), b.map(|v| (v.clone(), v.capacity())));
            n += 2;
        }
    }
    // G56: find_map and try_fold against core's: the result, and where the
    // iterator was left
    for len in 0..8usize {
        let v: Vec<u8> = (0..len as u8).map(|i| i * 30).collect();
        let mut sv = stdlite::vec::Vec::new();
        for x in &v {
            sv.push(*x);
        }
        for t in [0u8, 100, 200] {
            let mut a = stdlite::slice::SliceExt::iter(sv.as_slice());
            let mut b = v.iter();
            let fa = o(SIter::find_map(&mut a, |x: &u8| if *x > t { SOption::Some(*x as u32 * 2) } else { SOption::None }));
            let fb = b.find_map(|x| if *x > t { Some(*x as u32 * 2) } else { None });
            assert_eq!((fa, o(a.next()).copied()), (fb, b.next().copied()));
            let mut a = stdlite::slice::SliceExt::iter(sv.as_slice());
            let mut b = v.iter();
            let ta = o(SIter::try_fold(&mut a, t, |acc: u8, x: &u8| so(acc.checked_add(*x))));
            let tb = b.try_fold(t, |acc, x| acc.checked_add(*x));
            assert_eq!((ta, o(a.next()).copied()), (tb, b.next().copied()), "try_fold {} {}", len, t);
            let mut a = stdlite::slice::SliceExt::iter(sv.as_slice());
            let mut b = v.iter();
            let ra = r(SIter::try_fold(&mut a, 0u32, |acc: u32, x: &u8| if *x == 120 { SResult::Err(acc) } else { SResult::Ok(acc + *x as u32) }));
            let rb = b.try_fold(0u32, |acc, x| if *x == 120 { Err(acc) } else { Ok(acc + *x as u32) });
            assert_eq!((ra, o(a.next()).copied()), (rb, b.next().copied()));
            n += 3;
        }
    }
    println!("iter37_check: {} cases", n);
}
