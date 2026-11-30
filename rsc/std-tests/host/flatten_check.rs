// Host-only: G56's flatten and flat_map, G91's max_by/min_by and G87's
// comparisons against core's, by path. flatten and flat_map: every
// schedule of next, next_back, nth and nth_back over shapes of inner
// slices (size_hint each step; count, last and the rest at the end).
// max_by/min_by: the result and every compare call, with ties. eq, ne,
// lt, le, gt, ge, cmp and partial_cmp: every pair of short sequences
// (NaNs too), each item pulled logged, so the TrustedLen shortcut and the
// pull order are core's. Option::flatten. Built and run by ../run.sh.
use std::cell::RefCell;
use stdlite::iter::{DoubleEndedIterator as SDe, Iterator as SIter};
use stdlite::option::Option as SOption;
use stdlite::slice::SliceExt;

fn o<T>(x: SOption<T>) -> Option<T> {
    match x {
        SOption::Some(v) => Some(v),
        SOption::None => None,
    }
}

thread_local! {
    static LOG: RefCell<Vec<String>> = RefCell::new(Vec::new());
}
fn log(s: String) {
    LOG.with(|l| l.borrow_mut().push(s));
}
fn take_log() -> Vec<String> {
    LOG.with(|l| std::mem::take(&mut *l.borrow_mut()))
}

/// Steps 2 bits each: 0 next, 1 next_back, 2 nth(k), 3 nth_back(k).
fn drive<A, B>(mut a: A, mut b: B, ops: u32, what: &str) -> usize
where
    A: SDe<Item = u32> + Clone,
    B: DoubleEndedIterator<Item = u32> + Clone,
{
    for step in 0..4 {
        let k = (step % 3) as usize;
        let (x, y) = match (ops >> (2 * step)) & 3 {
            0 => (o(a.next()), b.next()),
            1 => (o(a.next_back()), b.next_back()),
            2 => (o(a.nth(k)), b.nth(k)),
            _ => (o(a.nth_back(k)), b.nth_back(k)),
        };
        assert_eq!(x, y, "{} ops {:x} step {}", what, ops, step);
        let (lo, hi) = SIter::size_hint(&a);
        assert_eq!((lo, o(hi)), b.size_hint(), "{} hint ops {:x} step {}", what, ops, step);
    }
    assert_eq!(SIter::count(a.clone()), b.clone().count(), "{} count", what);
    assert_eq!(o(SIter::last(a.clone())), b.clone().last(), "{} last", what);
    let mut rest = Vec::new();
    while let SOption::Some(x) = a.next() {
        rest.push(x);
    }
    assert_eq!(rest, b.collect::<Vec<_>>(), "{} rest", what);
    1
}

#[derive(Clone, Copy, Debug)]
struct K(u32, u32);

fn main() {
    let mut n = 0;
    // inner shapes: lengths 0..3 for up to 4 inner slices
    let pool: Vec<u32> = (0..12).collect();
    for shape in 0..256u32 {
        let k = (shape & 3) as usize + 1;
        let mut inner: Vec<&[u32]> = Vec::new();
        let mut at = 0;
        for i in 0..k {
            let len = ((shape >> (2 * i + 2)) & 3) as usize % 3;
            inner.push(&pool[at..at + len]);
            at += len;
        }
        let outer = &inner[..];
        for ops in 0..256u32 {
            // flatten: the outer items are &[u32] (IntoIterator), then copied
            let a = SIter::copied(SIter::flatten(SIter::copied(SliceExt::iter(outer))));
            let b = outer.iter().copied().flatten().copied();
            n += drive(a, b, ops, "flatten");
            let a = SIter::copied(SIter::flat_map(SIter::copied(SliceExt::iter(outer)), |s: &[u32]| s));
            let b = outer.iter().copied().flat_map(|s: &[u32]| s).copied();
            n += drive(a, b, ops, "flat_map");
        }
        // flat_map to an Option (an IntoIterator that isn't a slice)
        let a: Vec<u32> = {
            let mut it = SIter::flat_map(SIter::copied(SliceExt::iter(outer)), |s: &[u32]| if s.len() % 2 == 1 { stdlite::option::Option::Some(s.len() as u32) } else { stdlite::option::Option::None });
            let mut v = Vec::new();
            while let SOption::Some(x) = it.next() {
                v.push(x);
            }
            v
        };
        let b: Vec<u32> = outer.iter().flat_map(|s| if s.len() % 2 == 1 { Some(s.len() as u32) } else { None }).collect();
        assert_eq!(a, b);
    }
    // Option::flatten
    for x in [SOption::Some(SOption::Some(3)), SOption::Some(SOption::None), SOption::None] {
        let want = match &x {
            SOption::Some(SOption::Some(v)) => Some(Some(*v)),
            SOption::Some(SOption::None) => Some(None),
            SOption::None => None,
        }
        .flatten();
        assert_eq!(o(x.flatten()), want);
        n += 1;
    }
    // max_by / min_by: the result's id and every compare call
    let mut r: u64 = 7;
    for len in 0..12 {
        for _ in 0..40 {
            let v: Vec<K> = (0..len)
                .map(|i| {
                    r = r.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                    K((r >> 61) as u32, i)
                })
                .collect();
            let cmp = |a: &K, b: &K| {
                log(format!("{}:{}", a.1, b.1));
                a.0.cmp(&b.0)
            };
            let got = o(SIter::max_by(SIter::copied(SliceExt::iter(&v[..])), cmp)).map(|k| k.1);
            let gl = take_log();
            let want = v.iter().copied().max_by(cmp).map(|k| k.1);
            assert_eq!((got, gl), (want, take_log()), "max_by {:?}", v);
            let got = o(SIter::min_by(SIter::copied(SliceExt::iter(&v[..])), cmp)).map(|k| k.1);
            let gl = take_log();
            let want = v.iter().copied().min_by(cmp).map(|k| k.1);
            assert_eq!((got, gl), (want, take_log()), "min_by {:?}", v);
            n += 2;
        }
    }
    // the comparisons: sequences of 0..3 items over a small alphabet
    let alpha = [1.0f64, 2.0, f64::NAN];
    let mut seqs: Vec<Vec<f64>> = vec![vec![]];
    for len in 1..4 {
        let mut count = 1;
        for _ in 0..len {
            count *= alpha.len();
        }
        for code in 0..count {
            let mut c = code;
            let mut s = Vec::new();
            for _ in 0..len {
                s.push(alpha[c % alpha.len()]);
                c /= alpha.len();
            }
            seqs.push(s);
        }
    }
    for x in &seqs {
        for y in &seqs {
            macro_rules! both {
                ($m:ident, $show:expr) => {{
                    let a = SIter::map(SliceExt::iter(&x[..]), |v: &f64| { log(format!("a{}", v)); *v });
                    let b = SIter::map(SliceExt::iter(&y[..]), |v: &f64| { log(format!("b{}", v)); *v });
                    let got = $show(SIter::$m(a, b));
                    let gl = take_log();
                    let a = x.iter().map(|v| { log(format!("a{}", v)); *v });
                    let b = y.iter().map(|v| { log(format!("b{}", v)); *v });
                    let want = format!("{:?}", a.$m(b));
                    assert_eq!((got, gl), (want, take_log()), "{} {:?} {:?}", stringify!($m), x, y);
                    n += 1;
                }};
            }
            let b = |v: bool| format!("{:?}", v);
            both!(eq, b);
            both!(ne, b);
            both!(lt, b);
            both!(le, b);
            both!(gt, b);
            both!(ge, b);
            both!(partial_cmp, |v: SOption<std::cmp::Ordering>| format!("{:?}", o(v)));
            if !x.iter().chain(y.iter()).any(|v| v.is_nan()) {
                // cmp on the integers behind them (f64 isn't Ord)
                let (xi, yi): (Vec<i32>, Vec<i32>) = (x.iter().map(|v| *v as i32).collect(), y.iter().map(|v| *v as i32).collect());
                let a = SIter::map(SliceExt::iter(&xi[..]), |v: &i32| { log(format!("a{}", v)); *v });
                let bb = SIter::map(SliceExt::iter(&yi[..]), |v: &i32| { log(format!("b{}", v)); *v });
                let got = SIter::cmp(a, bb);
                let gl = take_log();
                let a = xi.iter().map(|v| { log(format!("a{}", v)); *v });
                let bb = yi.iter().map(|v| { log(format!("b{}", v)); *v });
                assert_eq!((got, gl), (a.cmp(bb), take_log()), "cmp {:?} {:?}", xi, yi);
                n += 1;
            }
        }
    }
    // eq without TrustedLen on one side (a filter): no shortcut, as core's
    for x in &seqs {
        for y in &seqs {
            let a = SIter::filter(SIter::map(SliceExt::iter(&x[..]), |v: &f64| { log(format!("a{}", v)); *v }), |_: &f64| true);
            let b = SIter::map(SliceExt::iter(&y[..]), |v: &f64| { log(format!("b{}", v)); *v });
            let got = SIter::eq(a, b);
            let gl = take_log();
            let a = x.iter().map(|v| { log(format!("a{}", v)); *v }).filter(|_| true);
            let b = y.iter().map(|v| { log(format!("b{}", v)); *v });
            assert_eq!((got, gl), (a.eq(b), take_log()), "eq filter {:?} {:?}", x, y);
            n += 1;
        }
    }
    println!("flatten_check: {} cases", n);
}
