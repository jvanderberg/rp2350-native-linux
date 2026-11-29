// Host-only: std-lite's iterators (std/iter.rs, slice.rs, vec.rs,
// string.rs) against core's. The same scenarios run twice, in module `c`
// over core's traits and in module `s` over std-lite's: a source iterator
// (`Probe`) logs each next/next_back it is asked for, and each scenario
// writes what it did, what came back and the log into a transcript. The
// two transcripts must match: the values, their order, how much of the
// input was consumed, and when (laziness). Built and run by ../run.sh.

use std::cell::RefCell;

thread_local! {
    static LOG: RefCell<Vec<String>> = RefCell::new(Vec::new());
}

fn log(s: String) {
    LOG.with(|l| l.borrow_mut().push(s));
}

fn take_log() -> String {
    LOG.with(|l| std::mem::take(&mut *l.borrow_mut()).join(" "))
}

/// A key compared by `k` only; `id` tells equal ones apart (min/max ties).
#[derive(Clone, Copy, Debug)]
pub struct K {
    k: i32,
    id: u32,
}
impl PartialEq for K {
    fn eq(&self, o: &K) -> bool {
        self.k == o.k
    }
}
impl Eq for K {}
impl PartialOrd for K {
    fn partial_cmp(&self, o: &K) -> Option<std::cmp::Ordering> {
        Some(self.k.cmp(&o.k))
    }
}
impl Ord for K {
    fn cmp(&self, o: &K) -> std::cmp::Ordering {
        self.k.cmp(&o.k)
    }
}

/// A small deterministic generator (an LCG).
pub struct Rng(u64);
impl Rng {
    pub fn below(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 33) % n
    }
}

/// `n` keys from 0..3 (so some tie), tagged `base + i`.
pub fn keys(r: &mut Rng, n: usize, base: u32) -> Vec<K> {
    (0..n).map(|i| K { k: r.below(3) as i32, id: base + i as u32 }).collect()
}

/// The scenarios, written once over whichever Iterator traits, Option,
/// Vec and String are in scope (core's in `c`, std-lite's in `s`).
macro_rules! scenarios {
    () => {
        pub struct Probe {
            name: &'static str,
            v: std::vec::Vec<super::K>,
            i: usize,
            j: usize,
        }

        impl Probe {
            pub fn new(name: &'static str, v: &[super::K]) -> Probe {
                Probe { name, v: v.to_vec(), i: 0, j: v.len() }
            }
        }

        impl Iterator for Probe {
            type Item = super::K;
            fn next(&mut self) -> Option<super::K> {
                let r = if self.i < self.j {
                    self.i += 1;
                    Some(self.v[self.i - 1])
                } else {
                    None
                };
                super::log(format!("{}.n{:?}", self.name, r.map_k()));
                r
            }
            fn size_hint(&self) -> (usize, Option<usize>) {
                (self.j - self.i, Some(self.j - self.i))
            }
        }

        impl DoubleEndedIterator for Probe {
            fn next_back(&mut self) -> Option<super::K> {
                let r = if self.i < self.j {
                    self.j -= 1;
                    Some(self.v[self.j])
                } else {
                    None
                };
                super::log(format!("{}.b{:?}", self.name, r.map_k()));
                r
            }
        }

        impl ExactSizeIterator for Probe {}

        /// Option<K> as a plain (key, id), for the logs.
        trait MapK {
            fn map_k(&self) -> std::option::Option<(i32, u32)>;
        }
        impl MapK for Option<super::K> {
            fn map_k(&self) -> std::option::Option<(i32, u32)> {
                match self {
                    Some(k) => std::option::Option::Some((k.k, k.id)),
                    None => std::option::Option::None,
                }
            }
        }

        /// Random single steps on a double-ended iterator; each step's
        /// result goes in `out` (Debug), with the probe log so far.
        macro_rules! de_ops {
            ($it:expr, $r:expr, $out:expr, $n:expr) => {{
                let it = &mut $it;
                for _ in 0..$n {
                    let s = match $r.below(6) {
                        0 => format!("next={:?}", it.next()),
                        1 => format!("back={:?}", it.next_back()),
                        2 => {
                            let k = $r.below(4) as usize;
                            format!("nth({})={:?}", k, it.nth(k))
                        }
                        3 => {
                            let k = $r.below(4) as usize;
                            format!("nth_back({})={:?}", k, it.nth_back(k))
                        }
                        4 => format!("hint={:?}", it.size_hint()),
                        _ => format!("len={:?}", it.len()),
                    };
                    $out.push(format!("{} [{}]", s, super::take_log()));
                }
            }};
        }

        /// The same, forward only.
        macro_rules! fw_ops {
            ($it:expr, $r:expr, $out:expr, $n:expr) => {{
                let it = &mut $it;
                for _ in 0..$n {
                    let s = match $r.below(3) {
                        0 => format!("next={:?}", it.next()),
                        1 => {
                            let k = $r.below(4) as usize;
                            format!("nth({})={:?}", k, it.nth(k))
                        }
                        _ => format!("hint={:?}", it.size_hint()),
                    };
                    $out.push(format!("{} [{}]", s, super::take_log()));
                }
            }};
        }

        /// One scenario: `which` picks the pipeline, `seed` the input
        /// and the steps.
        pub fn run(which: u32, seed: u64) -> std::vec::Vec<std::string::String> {
            let mut r = super::Rng(seed);
            let n = r.below(7) as usize;
            let m = r.below(5) as usize;
            let a = super::keys(&mut r, n, 0);
            let b = super::keys(&mut r, m, 100);
            let k = r.below(5) as usize;
            let s = 1 + r.below(3) as usize;
            let steps = 1 + r.below(9);
            let mut out = std::vec::Vec::new();
            let p = Probe::new("p", &a);
            let q = Probe::new("q", &b);
            super::take_log();
            match which {
                0 => {
                    let mut it = p;
                    de_ops!(it, r, out, steps);
                }
                1 => {
                    let mut it = p.enumerate();
                    out.push(format!("made [{}]", super::take_log()));
                    de_ops!(it, r, out, steps);
                }
                2 => {
                    let mut it = p.skip(k);
                    out.push(format!("made [{}]", super::take_log()));
                    de_ops!(it, r, out, steps);
                }
                3 => {
                    let mut it = p.take(k);
                    out.push(format!("made [{}]", super::take_log()));
                    de_ops!(it, r, out, steps);
                }
                4 => {
                    let mut it = p.step_by(s);
                    out.push(format!("made [{}]", super::take_log()));
                    fw_ops!(it, r, out, steps);
                }
                5 => {
                    let mut it = p.chain(q);
                    out.push(format!("made [{}]", super::take_log()));
                    fw_ops!(it, r, out, steps);
                }
                6 => {
                    let mut it = p.zip(q);
                    out.push(format!("made [{}]", super::take_log()));
                    de_ops!(it, r, out, steps);
                }
                7 => {
                    let mut it = p.rev();
                    out.push(format!("made [{}]", super::take_log()));
                    de_ops!(it, r, out, steps);
                }
                8 => {
                    let mut it = p.peekable();
                    out.push(format!("made [{}]", super::take_log()));
                    for _ in 0..steps {
                        let x = match r.below(5) {
                            0 => format!("peek={:?}", it.peek()),
                            1 => format!("next={:?}", it.next()),
                            2 => format!("back={:?}", it.next_back()),
                            3 => {
                                let k = r.below(4) as usize;
                                format!("nth({})={:?}", k, it.nth(k))
                            }
                            _ => format!("hint={:?}", it.size_hint()),
                        };
                        out.push(format!("{} [{}]", x, super::take_log()));
                    }
                }
                9 => {
                    let mut it = p.skip(k).take(s).rev();
                    out.push(format!("made [{}]", super::take_log()));
                    de_ops!(it, r, out, steps);
                }
                10 => {
                    let mut it = p.rev().step_by(s);
                    out.push(format!("made [{}]", super::take_log()));
                    fw_ops!(it, r, out, steps);
                }
                11 => {
                    let mut p = p;
                    {
                        let mut it = p.by_ref().take(k);
                        fw_ops!(it, r, out, steps);
                    }
                    out.push(format!("after: next={:?} [{}]", p.next(), super::take_log()));
                }
                12 => {
                    let mut it = p.enumerate().skip(s).peekable();
                    out.push(format!("made [{}]", super::take_log()));
                    out.push(format!("peek={:?}", it.peek()));
                    fw_ops!(it, r, out, steps);
                }
                13 => {
                    let mut it = p.chain(q).rev();
                    out.push(format!("made [{}]", super::take_log()));
                    fw_ops!(it, r, out, steps);
                }
                // the consumers
                14 => out.push(format!("count={} [{}]", p.count(), super::take_log())),
                15 => out.push(format!("last={:?} [{}]", p.last(), super::take_log())),
                16 => out.push(format!("max={:?} [{}]", p.max(), super::take_log())),
                17 => out.push(format!("min={:?} [{}]", p.min(), super::take_log())),
                18 => {
                    let v: Vec<super::K> = p.chain(q).collect();
                    out.push(format!("collect={:?} cap={} [{}]", v, v.capacity(), super::take_log()));
                }
                19 => out.push(format!("zip.count={} [{}]", p.zip(q).count(), super::take_log())),
                20 => out.push(format!("rev.last={:?} [{}]", p.rev().last(), super::take_log())),
                21 => out.push(format!("skip.max={:?} [{}]", p.skip(k).max(), super::take_log())),
                22 => out.push(format!("take.min={:?} [{}]", p.take(k).min(), super::take_log())),
                23 => {
                    let v: Vec<(usize, super::K)> = p.enumerate().rev().collect();
                    out.push(format!("collect={:?} cap={} [{}]", v, v.capacity(), super::take_log()));
                }
                24 => out.push(format!("step.last={:?} [{}]", p.step_by(s).last(), super::take_log())),
                _ => out.push(format!("zip.rev.count={} [{}]", p.zip(q).rev().count(), super::take_log())),
            }
            out
        }
    };
}

/// Over core's traits.
mod c {
    scenarios!();
}

/// Over std-lite's: its traits, Option and Vec shadow the prelude's.
mod s {
    #[allow(unused_imports)]
    use stdlite::iter::{DoubleEndedIterator, ExactSizeIterator, FromIterator, Iterator};
    use stdlite::option::Option::{self, None, Some};
    use stdlite::vec::Vec;
    scenarios!();
}

/// `Option`s of either library as core's, for comparing.
fn h(x: (usize, stdlite::option::Option<usize>)) -> (usize, Option<usize>) {
    (x.0, o(x.1))
}

fn o<T>(x: stdlite::option::Option<T>) -> Option<T> {
    match x {
        stdlite::option::Option::Some(v) => Some(v),
        stdlite::option::Option::None => None,
    }
}

fn main() {
    use stdlite::iter::{DoubleEndedIterator as SDe, ExactSizeIterator as SEx, Iterator as SIt};
    use stdlite::slice::SliceExt;

    let mut n = 0;
    for which in 0..26 {
        for seed in 0..300u64 {
            let a = c::run(which, seed);
            let b = s::run(which, seed);
            assert_eq!(a, b, "scenario {} seed {}", which, seed);
            n += 1;
        }
    }
    assert!(take_log().is_empty());

    // slices, Vec's IntoIter, ranges, sum/product, collect into String,
    // copied/cloned: by path against core
    for len in 0..7usize {
        let v: Vec<i32> = (0..len as i32).map(|x| x * 7 - 10).collect();
        let sv = {
            let mut w = stdlite::vec::Vec::new();
            for &x in &v {
                w.push(x);
            }
            w
        };
        // Iter / IterMut: every mix of front and back steps
        for mask in 0..(1u32 << len) {
            let mut a = SliceExt::iter(&v[..]);
            let mut b = v.iter();
            for bit in 0..len + 1 {
                if mask >> bit & 1 == 1 {
                    assert_eq!(o(SDe::next_back(&mut a)), b.next_back());
                } else {
                    assert_eq!(o(SIt::next(&mut a)), b.next());
                }
                assert_eq!(a.as_slice(), b.as_slice());
                assert_eq!(SEx::len(&a), b.len());
            }
            let mut x = v.clone();
            let mut y = v.clone();
            {
                let mut a = SliceExt::iter_mut(&mut x[..]);
                let mut b = y.iter_mut();
                for bit in 0..len + 1 {
                    let (p, q) = if mask >> bit & 1 == 1 { (o(SDe::next_back(&mut a)), b.next_back()) } else { (o(SIt::next(&mut a)), b.next()) };
                    assert_eq!(p.is_some(), q.is_some());
                    if let (Some(p), Some(q)) = (p, q) {
                        *p += bit as i32;
                        *q += bit as i32;
                    }
                }
            }
            assert_eq!(x, y);
            // Vec's IntoIter, the same steps, then what's left
            let mut a = stdlite::iter::IntoIterator::into_iter(sv.clone());
            let mut b = v.clone().into_iter();
            for bit in 0..len / 2 {
                if mask >> bit & 1 == 1 {
                    assert_eq!(o(SDe::next_back(&mut a)), b.next_back());
                } else {
                    assert_eq!(o(SIt::next(&mut a)), b.next());
                }
            }
            assert_eq!(a.as_slice(), b.as_slice());
            assert_eq!(h(SIt::size_hint(&a)), b.size_hint());
        }
        for k in 0..len + 2 {
            let mut a = SliceExt::iter(&v[..]);
            let mut b = v.iter();
            assert_eq!(o(SIt::nth(&mut a, k)), b.nth(k));
            assert_eq!(a.as_slice(), b.as_slice());
            let mut a = SliceExt::iter(&v[..]);
            let mut b = v.iter();
            assert_eq!(o(SDe::nth_back(&mut a, k)), b.nth_back(k));
            assert_eq!(a.as_slice(), b.as_slice());
            let mut x = v.clone();
            let mut y = v.clone();
            let mut a = SliceExt::iter_mut(&mut x[..]);
            let mut b = y.iter_mut();
            assert_eq!(o(SIt::nth(&mut a, k)).map(|r| *r), b.nth(k).map(|r| *r));
            assert_eq!(a.into_slice(), b.into_slice());
        }
        // sum, product, collect, copied, cloned
        let s1: i32 = SIt::sum(SliceExt::iter(&v[..]));
        assert_eq!(s1, v.iter().sum::<i32>());
        let s2: i32 = SIt::sum(SIt::copied(SliceExt::iter(&v[..])));
        assert_eq!(s2, v.iter().copied().sum::<i32>());
        let small: Vec<i64> = v.iter().map(|&x| (x % 5) as i64).collect();
        let p1: i64 = SIt::product(SliceExt::iter(&small[..]));
        assert_eq!(p1, small.iter().product::<i64>());
        let f: Vec<f64> = v.iter().map(|&x| x as f64 * 0.5).collect();
        let fs: f64 = SIt::sum(SliceExt::iter(&f[..]));
        let fc: f64 = f.iter().sum();
        assert_eq!(format!("{:?}", fs), format!("{:?}", fc), "f64 sum of {:?}", f);
        let fp: f32 = SIt::product(SliceExt::iter(&f.iter().map(|&x| x as f32).collect::<Vec<_>>()[..]));
        assert_eq!(format!("{:?}", fp), format!("{:?}", f.iter().map(|&x| x as f32).product::<f32>()));
        let cv: stdlite::vec::Vec<i32> = SIt::collect(SIt::cloned(SliceExt::iter(&v[..])));
        let cc: Vec<i32> = v.iter().cloned().collect();
        assert_eq!(cv.as_slice(), &cc[..]);
        assert_eq!(cv.capacity(), cc.capacity(), "collect capacity");
        let chars: Vec<char> = "aé€🦀z".chars().take(len).collect();
        let st: stdlite::string::String = SIt::collect(SIt::copied(SliceExt::iter(&chars[..])));
        let sc: String = chars.iter().copied().collect();
        assert_eq!(st.as_str(), sc);
        assert_eq!(st.capacity(), sc.capacity(), "String collect capacity");
        let st: stdlite::string::String = SIt::collect(SliceExt::iter(&chars[..]));
        assert_eq!(st.as_str(), sc);
        let words = ["ab", "", "cde", "f", "gh", "ij"];
        let st: stdlite::string::String = SIt::collect(SIt::copied(SliceExt::iter(&words[..len])));
        assert_eq!(st.as_str(), words[..len].concat());
        let owned: stdlite::vec::Vec<stdlite::string::String> = SIt::collect(StrIter { w: &words[..len], i: 0 });
        let joined: stdlite::string::String = SIt::collect(stdlite::iter::IntoIterator::into_iter(owned));
        assert_eq!(joined.as_str(), words[..len].concat());
        // Extend
        let mut e = sv.clone();
        stdlite::iter::Extend::extend(&mut e, SIt::copied(SliceExt::iter(&v[..])));
        let mut ec = v.clone();
        ec.extend(v.iter().copied());
        assert_eq!(e.as_slice(), &ec[..]);
        assert_eq!(e.capacity(), ec.capacity(), "extend capacity");
    }
    // zero-sized items: slices of () and of an 8-aligned ZST, and a Vec
    // of a ZST that counts its drops, every mix of front and back steps
    #[derive(Debug, PartialEq, Clone, Copy)]
    struct Z8([u64; 0]);
    thread_local! {
        static DROPS: std::cell::Cell<usize> = std::cell::Cell::new(0);
    }
    #[derive(Debug, PartialEq)]
    struct ZD;
    impl Drop for ZD {
        fn drop(&mut self) {
            DROPS.with(|d| d.set(d.get() + 1));
        }
    }
    for len in 0..6usize {
        let u = vec![(); len];
        let z = vec![Z8([]); len];
        for mask in 0..(1u32 << (len + 1)) {
            let mut a = SliceExt::iter(&u[..]);
            let mut b = u.iter();
            let mut c = SliceExt::iter(&z[..]);
            let mut d = z.iter();
            let mut zz = z.clone();
            let mut zm = SliceExt::iter_mut(&mut zz[..]);
            for bit in 0..len + 1 {
                if mask >> bit & 1 == 1 {
                    assert_eq!(o(SDe::next_back(&mut a)), b.next_back());
                    let x = o(SDe::next_back(&mut c));
                    assert_eq!(x, d.next_back());
                    if let Some(r) = x {
                        assert_eq!(r as *const Z8 as usize % 8, 0, "aligned");
                    }
                    assert!(o(SDe::next_back(&mut zm)).is_some() == (bit < len));
                } else {
                    assert_eq!(o(SIt::next(&mut a)), b.next());
                    assert_eq!(o(SIt::next(&mut c)), d.next());
                    assert!(o(SIt::next(&mut zm)).is_some() == (bit < len));
                }
                assert_eq!(SEx::len(&a), b.len());
                assert_eq!(SEx::len(&c), d.len());
                assert_eq!(a.as_slice().len(), b.as_slice().len());
                assert_eq!(h(SIt::size_hint(&zm)), (len - (bit + 1).min(len), Some(len - (bit + 1).min(len))));
            }
            for k in 0..len + 2 {
                let mut a = SliceExt::iter(&u[..]);
                let mut b = u.iter();
                assert_eq!(o(SIt::nth(&mut a, k)), b.nth(k));
                assert_eq!(SEx::len(&a), b.len());
                assert_eq!(o(SDe::nth_back(&mut a, 0)), b.nth_back(0));
                assert_eq!(SEx::len(&a), b.len());
                let mut a = SliceExt::iter(&z[..]);
                let mut b = z.iter();
                assert_eq!(o(SDe::nth_back(&mut a, k)), b.nth_back(k));
                assert_eq!(SEx::len(&a), b.len());
            }
            assert_eq!(SIt::count(SliceExt::iter(&u[..])), len);
            // Vec<ZD>'s IntoIter: the steps, then the rest dropped with it
            DROPS.with(|d| d.set(0));
            {
                let mut v = stdlite::vec::Vec::new();
                for _ in 0..len {
                    v.push(ZD);
                }
                let mut it = stdlite::iter::IntoIterator::into_iter(v);
                let mut taken = 0;
                for bit in 0..len / 2 + 1 {
                    let x = if mask >> bit & 1 == 1 { o(SDe::next_back(&mut it)) } else { o(SIt::next(&mut it)) };
                    if x.is_some() {
                        taken += 1;
                    }
                    drop(x);
                    assert_eq!(DROPS.with(|d| d.get()), taken);
                    assert_eq!(SEx::len(&it), len - taken);
                    assert_eq!(it.as_slice().len(), len - taken);
                }
            }
            assert_eq!(DROPS.with(|d| d.get()), len, "every ZD dropped once");
        }
    }
    // Vec<String>'s IntoIter, interleaved, and the rest dropped (the
    // shim's block table catches a double free or a leak)
    for len in 0..6usize {
        for mask in 0..(1u32 << len) {
            let mut v = stdlite::vec::Vec::new();
            let mut w = Vec::new();
            for i in 0..len {
                v.push(stdlite::string::String::from(format!("s{}", i).as_str()));
                w.push(format!("s{}", i));
            }
            let mut a = stdlite::iter::IntoIterator::into_iter(v);
            let mut b = w.into_iter();
            for bit in 0..len / 2 + 1 {
                let (x, y) = if mask >> bit & 1 == 1 { (o(SDe::next_back(&mut a)), b.next_back()) } else { (o(SIt::next(&mut a)), b.next()) };
                assert_eq!(x.as_ref().map(|s| s.as_str()), y.as_deref());
                assert_eq!(a.as_slice().iter().map(|s| s.as_str()).collect::<Vec<_>>(), b.as_slice());
            }
        }
    }
    assert_eq!(format!("{:?}", SIt::sum::<f64>(SliceExt::iter(&[0.0f64; 0][..]))), format!("{:?}", [0.0f64; 0].iter().sum::<f64>()));

    // collect's capacity (core's TrustedLen / TrustedRandomAccess paths)
    // for the adapters over slices, ranges and Vec's IntoIter
    macro_rules! capcheck {
        ($v:ident, $sv:ident, $($m:tt)*) => {{
            let a: stdlite::vec::Vec<_> = SIt::collect(SliceExt::iter($sv.as_slice()) $($m)*);
            let b: Vec<_> = $v.iter() $($m)*.collect();
            assert_eq!((a.len(), a.capacity()), (b.len(), b.capacity()), "{}", stringify!($($m)*));
        }};
    }
    for len in 0..9usize {
        let v: Vec<u32> = (0..len as u32).collect();
        let sv: stdlite::vec::Vec<u32> = SIt::collect(stdlite::ops::Range { start: 0u32, end: len as u32 });
        let w: Vec<u8> = (0..len as u8).collect();
        let sw: stdlite::vec::Vec<u8> = SIt::collect(stdlite::ops::Range { start: 0u8, end: len as u8 });
        capcheck!(v, sv,);
        capcheck!(v, sv, .rev());
        capcheck!(v, sv, .skip(1));
        capcheck!(v, sv, .skip(2).skip(1));
        capcheck!(v, sv, .rev().skip(1));
        capcheck!(v, sv, .take(3).skip(1));
        capcheck!(v, sv, .step_by(2));
        capcheck!(v, sv, .rev().step_by(2));
        capcheck!(v, sv, .enumerate().step_by(3));
        capcheck!(v, sv, .skip(1).step_by(2));
        capcheck!(v, sv, .step_by(2).skip(1));
        macro_rules! two {
            ($($m:tt)*) => {{
                let a: stdlite::vec::Vec<_> = SIt::collect(SliceExt::iter(sv.as_slice()) $($m)*(SliceExt::iter(sv.as_slice())));
                let b: Vec<_> = v.iter() $($m)*(v.iter()).collect();
                assert_eq!((a.len(), a.capacity()), (b.len(), b.capacity()), "{}", stringify!($($m)*));
            }};
        }
        two!(.chain);
        two!(.zip);
        let a: stdlite::vec::Vec<_> = SIt::collect(SIt::skip(SIt::chain(SliceExt::iter(sv.as_slice()), SliceExt::iter(sv.as_slice())), 1));
        let b: Vec<_> = v.iter().chain(v.iter()).skip(1).collect();
        assert_eq!(a.capacity(), b.capacity(), "chain skip");
        let a: stdlite::vec::Vec<_> = SIt::collect(SIt::skip(SIt::zip(SliceExt::iter(sv.as_slice()), SIt::rev(SliceExt::iter(sv.as_slice()))), 1));
        let b: Vec<_> = v.iter().zip(v.iter().rev()).skip(1).collect();
        assert_eq!(a.capacity(), b.capacity(), "zip rev skip");
        let a: stdlite::vec::Vec<_> = SIt::collect(SIt::skip(SIt::zip(SliceExt::iter(sv.as_slice()), SIt::skip(SliceExt::iter(sv.as_slice()), 1)), 1));
        let b: Vec<_> = v.iter().zip(v.iter().skip(1)).skip(1).collect();
        assert_eq!(a.capacity(), b.capacity(), "zip skip skip");
        capcheck!(v, sv, .peekable());
        capcheck!(v, sv, .peekable().skip(1));
        capcheck!(v, sv, .take(5).rev());
        capcheck!(v, sv, .copied().skip(1));
        capcheck!(v, sv, .cloned().step_by(2));
        capcheck!(v, sv, .enumerate().rev().take(4));
        capcheck!(w, sw, .skip(1));
        capcheck!(w, sw, .rev().skip(1));
        capcheck!(w, sw, .step_by(3).rev());
        // ranges and Vec's IntoIter
        let a: stdlite::vec::Vec<u32> = SIt::collect(SIt::skip(stdlite::ops::Range { start: 0u32, end: len as u32 }, 1));
        let b: Vec<u32> = (0..len as u32).skip(1).collect();
        assert_eq!(a.capacity(), b.capacity(), "range skip");
        let a: stdlite::vec::Vec<i64> = SIt::collect(SIt::step_by(stdlite::ops::Range { start: 0i64, end: len as i64 }, 2));
        let b: Vec<i64> = (0..len as i64).step_by(2).collect();
        assert_eq!(a.capacity(), b.capacity(), "range step_by");
        let a: stdlite::vec::Vec<u32> = SIt::collect(SIt::rev(stdlite::iter::IntoIterator::into_iter(sv.clone())));
        let b: Vec<u32> = v.clone().into_iter().rev().collect();
        assert_eq!(a.capacity(), b.capacity(), "into_iter rev");
        let a: stdlite::vec::Vec<u32> = SIt::collect(SIt::step_by(stdlite::iter::IntoIterator::into_iter(sv.clone()), 2));
        let b: Vec<u32> = v.clone().into_iter().step_by(2).collect();
        assert_eq!(a.capacity(), b.capacity(), "into_iter step_by");
        let mut ev = sv.clone();
        stdlite::iter::Extend::extend(&mut ev, SIt::skip(SliceExt::iter(&v[..]).copied(), 1));
        let mut ec = v.clone();
        ec.extend(v.iter().copied().skip(1));
        assert_eq!(ev.capacity(), ec.capacity(), "extend");
    }

    // Range: every small range of each width, stepping both ways
    macro_rules! ranges {
        ($($t:ty),*) => {$({
            let ends: Vec<$t> = vec![<$t>::MIN, <$t>::MIN + 1, 0, 1, 5, <$t>::MAX - 1, <$t>::MAX];
            for &a in &ends {
                for &b in &ends {
                    let mut x = stdlite::ops::Range { start: a, end: b };
                    let mut y = a..b;
                    assert_eq!(h(SIt::size_hint(&x)), y.size_hint(), "{:?}..{:?}", a, b);
                    assert_eq!(x.is_empty(), y.is_empty());
                    for step in 0..4usize {
                        match step % 4 {
                            0 => assert_eq!(o(SIt::next(&mut x)), y.next()),
                            1 => assert_eq!(o(SDe::next_back(&mut x)), y.next_back()),
                            2 => assert_eq!(o(SIt::nth(&mut x, 2)), y.nth(2)),
                            _ => assert_eq!(o(SDe::nth_back(&mut x, 1)), y.nth_back(1)),
                        }
                        assert_eq!((x.start, x.end), (y.start, y.end), "{:?}..{:?} step {}", a, b, step);
                        assert_eq!(h(SIt::size_hint(&x)), y.size_hint());
                    }
                    for n in [0usize, 1, 3, usize::MAX / 2, usize::MAX] {
                        let mut x = stdlite::ops::Range { start: a, end: b };
                        let mut y = a..b;
                        assert_eq!(o(SIt::nth(&mut x, n)), y.nth(n), "nth {}", n);
                        assert_eq!((x.start, x.end), (y.start, y.end));
                        let mut x = stdlite::ops::Range { start: a, end: b };
                        let mut y = a..b;
                        assert_eq!(o(SDe::nth_back(&mut x, n)), y.nth_back(n), "nth_back {}", n);
                        assert_eq!((x.start, x.end), (y.start, y.end));
                    }
                    for c in [a, b, 0 as $t] {
                        assert_eq!(stdlite::ops::Range { start: a, end: b }.contains(&c), (a..b).contains(&c));
                    }
                }
            }
            let x = stdlite::ops::Range { start: 3 as $t, end: 9 as $t };
            assert_eq!(format!("{:?}", x), format!("{:?}", 3 as $t..9 as $t));
            let v: stdlite::vec::Vec<$t> = SIt::collect(SIt::rev(stdlite::ops::Range { start: 0 as $t, end: 5 as $t }));
            assert_eq!(v.as_slice(), &(0 as $t..5 as $t).rev().collect::<Vec<$t>>()[..]);
            let s: $t = SIt::sum(stdlite::ops::Range { start: 0 as $t, end: 5 as $t });
            assert_eq!(s, (0 as $t..5 as $t).sum::<$t>());
        })*};
    }
    ranges!(i8, i16, i32, i64, isize, u8, u16, u32, u64, usize);
    assert_eq!(SEx::len(&stdlite::ops::Range { start: -3i32, end: 4 }), (-3i32..4).len());
    assert_eq!(stdlite::intrinsics::live_blocks(), 0, "a block leaked");
    println!("iter_check ok ({} scenarios)", n);
}

/// `&str`s as Strings (no `map` before closures).
struct StrIter<'a> {
    w: &'a [&'a str],
    i: usize,
}
impl<'a> stdlite::iter::Iterator for StrIter<'a> {
    type Item = stdlite::string::String;
    fn next(&mut self) -> stdlite::option::Option<stdlite::string::String> {
        if self.i < self.w.len() {
            self.i += 1;
            stdlite::option::Option::Some(stdlite::string::String::from(self.w[self.i - 1]))
        } else {
            stdlite::option::Option::None
        }
    }
}
