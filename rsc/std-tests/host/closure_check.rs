// Host-only: std-lite's closure methods (phase 2: std/iter.rs's adapters
// and consumers, sort_by, sort_by_key, retain, Option's and Result's,
// the entry API's) against core's and std's. As in iter_check.rs, the
// same scenarios run in module `c` over core's and in module `s` over
// std-lite's; the source iterator logs each next/next_back it is asked
// for and each closure logs its call, so the two transcripts show the
// values, the calls and their order (laziness included). Built and run by
// ../run.sh.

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

/// A key compared by `k` only; `id` tells equal ones apart.
#[derive(Clone, Copy, Debug)]
pub struct K {
    k: i32,
    id: u32,
}

pub struct Rng(u64);
impl Rng {
    pub fn below(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 33) % n
    }
}

pub fn keys(r: &mut Rng, n: usize, base: u32) -> Vec<K> {
    (0..n).map(|i| K { k: r.below(4) as i32, id: base + i as u32 }).collect()
}

/// A logged comparison: `a.k` against `b.k` (ids tell which were asked).
pub fn cmp_logged(a: &K, b: &K) -> std::cmp::Ordering {
    log(format!("c{}:{}", a.id, b.id));
    a.k.cmp(&b.k)
}

pub fn ids(v: &[K]) -> Vec<u32> {
    v.iter().map(|x| x.id).collect()
}

/// A key that logs as it drops (max_by_key/min_by_key's drop order).
#[derive(PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct DK(i32, u32);
impl Drop for DK {
    fn drop(&mut self) {
        log(format!("d{}", self.1));
    }
}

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
                    std::option::Option::Some(self.v[self.i - 1])
                } else {
                    std::option::Option::None
                };
                super::log(format!("{}.n{:?}", self.name, r.map(|k| k.id)));
                match r {
                    std::option::Option::Some(k) => Some(k),
                    std::option::Option::None => None,
                }
            }
            fn size_hint(&self) -> (usize, Option<usize>) {
                (self.j - self.i, Some(self.j - self.i))
            }
        }

        impl DoubleEndedIterator for Probe {
            fn next_back(&mut self) -> Option<super::K> {
                let r = if self.i < self.j {
                    self.j -= 1;
                    std::option::Option::Some(self.v[self.j])
                } else {
                    std::option::Option::None
                };
                super::log(format!("{}.b{:?}", self.name, r.map(|k| k.id)));
                match r {
                    std::option::Option::Some(k) => Some(k),
                    std::option::Option::None => None,
                }
            }
        }

        impl ExactSizeIterator for Probe {}

        /// (Not flat_map's inner ones: when core drops one that has ended
        /// depends on the method, see FlatMap in std/iter.rs.)
        impl Drop for Probe {
            fn drop(&mut self) {
                if self.name != "i" {
                    super::log(format!("{}.drop", self.name));
                }
            }
        }

        /// Random steps: `$kinds` 3 is forward only, 5 adds the back
        /// end, 6 adds `len`.
        macro_rules! ops {
            ($it:expr, $r:expr, $out:expr, $n:expr, $kinds:tt) => {{
                let it = &mut $it;
                for _ in 0..$n {
                    let s = match $r.below($kinds) {
                        0 => format!("next={:?}", it.next()),
                        1 => {
                            let k = $r.below(4) as usize;
                            format!("nth({})={:?}", k, it.nth(k))
                        }
                        2 => format!("hint={:?}", it.size_hint()),
                        x => ops!(@more $kinds, it, $r, x),
                    };
                    $out.push(format!("{} [{}]", s, super::take_log()));
                }
            }};
            (@more 3, $it:ident, $r:expr, $x:ident) => {{
                let _ = $x;
                unreachable!()
            }};
            (@more 5, $it:ident, $r:expr, $x:ident) => {
                match $x {
                    3 => format!("back={:?}", $it.next_back()),
                    _ => {
                        let k = $r.below(4) as usize;
                        format!("nth_back({})={:?}", k, $it.nth_back(k))
                    }
                }
            };
            (@more 6, $it:ident, $r:expr, $x:ident) => {
                match $x {
                    3 => format!("back={:?}", $it.next_back()),
                    4 => {
                        let k = $r.below(4) as usize;
                        format!("nth_back({})={:?}", k, $it.nth_back(k))
                    }
                    _ => format!("len={:?}", $it.len()),
                }
            };
        }

        /// Logs the call; true unless the key is `k`.
        fn not_k(x: &super::K, k: i32) -> bool {
            super::log(format!("p{}", x.id));
            x.k != k
        }

        /// An inner iterator for flat_map: `x.k` copies of x, ids x.id*10+i.
        fn inner(x: super::K) -> Probe {
            super::log(format!("f{}", x.id));
            let mut v = std::vec::Vec::new();
            for i in 0..x.k as u32 {
                v.push(super::K { k: x.k, id: x.id * 10 + i });
            }
            Probe::new("i", &v)
        }

        pub fn run(which: u32, seed: u64) -> std::vec::Vec<std::string::String> {
            let mut r = super::Rng(seed);
            let n = r.below(7) as usize;
            let m = r.below(4) as usize;
            let a = super::keys(&mut r, n, 1);
            let b = super::keys(&mut r, m, 101);
            let k = r.below(4) as i32;
            let steps = 1 + r.below(9);
            let mut out = std::vec::Vec::new();
            super::take_log();
            {
            let p = Probe::new("p", &a);
            let q = Probe::new("q", &b);
            out.push(format!("made p q [{}]", super::take_log()));
            match which {
                0 => {
                    let mut it = p.map(|x| {
                        super::log(format!("m{}", x.id));
                        x.id
                    });
                    out.push(format!("made [{}]", super::take_log()));
                    ops!(it, r, out, steps, 6);
                }
                1 => {
                    let mut it = p.filter(|x| not_k(x, k));
                    out.push(format!("made [{}]", super::take_log()));
                    ops!(it, r, out, steps, 5);
                }
                2 => {
                    let mut it = p.filter_map(|x| if not_k(&x, k) { Some(x.id) } else { None });
                    out.push(format!("made [{}]", super::take_log()));
                    ops!(it, r, out, steps, 3);
                }
                3 => {
                    let mut it = p.take_while(|x| not_k(x, k));
                    out.push(format!("made [{}]", super::take_log()));
                    ops!(it, r, out, steps, 3);
                }
                4 => {
                    let mut it = p.skip_while(|x| not_k(x, k));
                    out.push(format!("made [{}]", super::take_log()));
                    ops!(it, r, out, steps, 3);
                }
                5 => {
                    let mut it = p.flat_map(inner);
                    out.push(format!("made [{}]", super::take_log()));
                    ops!(it, r, out, steps, 5);
                }
                6 => {
                    let mut it = p.chain(q).map(|x| {
                        super::log(format!("m{}", x.id));
                        x.id
                    }).rev();
                    out.push(format!("made [{}]", super::take_log()));
                    ops!(it, r, out, steps, 5);
                }
                7 => {
                    let mut it = p.map(|x| x.id).filter(|x| {
                        super::log(format!("p{}", x));
                        *x % 2 == 0
                    }).enumerate();
                    out.push(format!("made [{}]", super::take_log()));
                    ops!(it, r, out, steps, 3);
                }
                // the consumers
                8 => {
                    let s = p.fold(0, |acc, x| {
                        super::log(format!("a{}", x.id));
                        acc * 3 + x.k
                    });
                    out.push(format!("fold={} [{}]", s, super::take_log()));
                }
                9 => {
                    p.for_each(|x| super::log(format!("e{}", x.id)));
                    out.push(format!("for_each [{}]", super::take_log()));
                }
                10 => {
                    let mut p = p;
                    let x = p.any(|x| !not_k(&x, k));
                    out.push(format!("any={} [{}] next={:?} [{}]", x, super::take_log(), p.next(), super::take_log()));
                }
                11 => {
                    let mut p = p;
                    let x = p.all(|x| not_k(&x, k));
                    out.push(format!("all={} [{}] next={:?} [{}]", x, super::take_log(), p.next(), super::take_log()));
                }
                12 => {
                    let mut p = p;
                    let x = p.find(|x| !not_k(x, k));
                    out.push(format!("find={:?} [{}] next={:?} [{}]", x, super::take_log(), p.next(), super::take_log()));
                }
                13 => {
                    let mut p = p;
                    let x = p.position(|x| !not_k(&x, k));
                    out.push(format!("position={:?} [{}] next={:?} [{}]", x, super::take_log(), p.next(), super::take_log()));
                }
                14 => {
                    let x = p.max_by_key(|x| {
                        super::log(format!("k{}", x.id));
                        super::DK(x.k, x.id)
                    });
                    out.push(format!("max_by_key={:?} [{}]", x, super::take_log()));
                }
                15 => {
                    let x = p.min_by_key(|x| {
                        super::log(format!("k{}", x.id));
                        super::DK(x.k, x.id)
                    });
                    out.push(format!("min_by_key={:?} [{}]", x, super::take_log()));
                }
                16 => {
                    let v: Vec<u32> = p.map(|x| x.id).collect();
                    out.push(format!("map.collect={:?} cap={} [{}]", v, v.capacity(), super::take_log()));
                }
                17 => {
                    let v: Vec<super::K> = p.filter(|x| not_k(x, k)).collect();
                    out.push(format!("filter.collect={:?} cap={} [{}]", v, v.capacity(), super::take_log()));
                }
                18 => {
                    let v: Vec<super::K> = p.flat_map(inner).collect();
                    out.push(format!("flat_map.collect={:?} cap={} [{}]", v, v.capacity(), super::take_log()));
                }
                19 => {
                    let mut it = p.map(|x| {
                        super::log(format!("m{}", x.id));
                        x.id
                    });
                    let x = it.nth(k as usize);
                    out.push(format!("map.nth={:?} [{}] count={} [{}]", x, super::take_log(), it.count(), super::take_log()));
                }
                20 => {
                    let x = p.skip_while(|x| not_k(x, k)).take_while(|x| not_k(x, (k + 1) % 4)).count();
                    out.push(format!("while.count={} [{}]", x, super::take_log()));
                }
                21 => {
                    let mut it = p.flat_map(inner).rev();
                    out.push(format!("made [{}]", super::take_log()));
                    ops!(it, r, out, steps, 3);
                }
                // outside Iterator
                22 => {
                    let mut v: Vec<super::K> = Vec::new();
                    for x in &a {
                        v.push(*x);
                    }
                    v.sort_by(super::cmp_logged);
                    let ids = super::ids(&v);
                    out.push(format!("sort_by={:?} [{}]", ids, super::take_log()));
                    v.sort_by_key(|x| {
                        super::log(format!("k{}", x.id));
                        -x.k
                    });
                    let ids = super::ids(&v);
                    out.push(format!("sort_by_key={:?} [{}]", ids, super::take_log()));
                    v.retain(|x| not_k(x, k));
                    let ids = super::ids(&v);
                    out.push(format!("retain={:?} cap={} [{}]", ids, v.capacity(), super::take_log()));
                }
                23 => {
                    let o = if n % 2 == 0 { Some(n) } else { None };
                    let e: Result<usize, usize> = if n % 3 == 0 { Ok(n) } else { Err(m) };
                    let s = format!(
                        "{:?} {:?} {} {:?} {:?} {:?}",
                        o.map(|x| {
                            super::log(format!("map{}", x));
                            x + 1
                        }),
                        o.and_then(|x| {
                            super::log(format!("and_then{}", x));
                            if x > 2 { Some(x) } else { None }
                        }),
                        o.unwrap_or_else(|| {
                            super::log(format!("else"));
                            99
                        }),
                        o.ok_or_else(|| {
                            super::log(format!("ok_or_else"));
                            m
                        }),
                        e.map(|x| {
                            super::log(format!("rmap{}", x));
                            x * 2
                        }),
                        e.map_err(|x| {
                            super::log(format!("map_err{}", x));
                            x + 7
                        })
                    );
                    out.push(format!("{} [{}]", s, super::take_log()));
                }
                _ => {
                    let mut h = HashMap::new();
                    for x in &a {
                        h.entry(x.k as u32)
                            .and_modify(|c: &mut u32| {
                                super::log(format!("mod{}", x.id));
                                *c += x.id
                            })
                            .or_insert_with(|| {
                                super::log(format!("ins{}", x.id));
                                x.id
                            });
                    }
                    let mut kv = std::vec::Vec::new();
                    for i in 0..4u32 {
                        kv.push((i, h.get(&i).copied()));
                    }
                    out.push(format!("entry={:?} [{}]", kv, super::take_log()));
                }
            }
            }
            // what was dropped at the end, and in what order
            out.push(format!("end [{}]", super::take_log()));
            out
        }
    };
}


/// Drops with a log (vec IntoIter's drop order in a Zip).
pub struct D(pub u32);
impl Drop for D {
    fn drop(&mut self) {
        log(format!("d{}", self.0));
    }
}

/// Zip's laziness, against core's TrustedRandomAccess and TrustedLen
/// specializations: each side's kind (`side!`), length and consumer; the
/// sides log each item they make, so an extra `next` on the longer side
/// shows. (Z's fuzz repro: wrong-output-zip-extra-next.)
macro_rules! zips {
    () => {
        pub fn lg(t: char, x: u32) -> u32 {
            super::log(format!("{}{}", t, x));
            x
        }

        pub fn vecu(lo: u32, n: u32) -> Vec<u32> {
            let mut v = Vec::new();
            for i in 0..n {
                v.push(lo + i);
            }
            v
        }

        pub fn vecd(lo: u32, n: u32) -> Vec<super::D> {
            let mut v = Vec::new();
            for i in 0..n {
                v.push(super::D(lo + i));
            }
            v
        }

        macro_rules! side {
            ($k:expr, $lo:expr, $n:expr, $t:expr, |$it:ident| $body:expr) => {
                match $k {
                    0 => { let $it = rng($lo, $lo + $n); $body }
                    1 => { let $it = rng($lo, $lo + $n).map(move |x: u32| lg($t, x)); $body }
                    2 => { let d = vecu($lo, $n); let $it = sl(&d).map(move |x: &u32| lg($t, *x)); $body }
                    3 => { let $it = vecu($lo, $n).into_iter().map(move |x: u32| lg($t, x)); $body }
                    4 => { let $it = vecd($lo, $n).into_iter().map(move |d: super::D| lg($t, d.0)); $body }
                    5 => { let $it = rng($lo, $lo + $n).map(move |x: u32| lg($t, x)).enumerate().map(|p: (usize, u32)| p.1 + p.0 as u32); $body }
                    6 => { let $it = rng($lo, $lo + $n + 2).map(move |x: u32| lg($t, x)).skip(2); $body }
                    7 => { let $it = rng($lo, $lo + $n + 2).map(move |x: u32| lg($t, x)).take($n as usize); $body }
                    8 => { let $it = rng($lo, $lo + 1).chain(rng($lo + 1, $lo + $n)).map(move |x: u32| lg($t, x)); $body }
                    9 => { let $it = rng($lo, $lo + $n + 1).map(move |x: u32| lg($t, x)).filter(|x: &u32| *x % 5 != 4); $body }
                    10 => { let $it = rng64($lo as u64, ($lo + $n) as u64).map(move |x: u64| lg($t, x as u32)); $body }
                    11 => { let d = vecu($lo, $n); let $it = sl(&d).copied().map(move |x: u32| lg($t, x)); $body }
                    // G123: Skip and Take over vec's and an array's IntoIter
                    12 => { let $it = vecu($lo, $n + 2).into_iter().skip(2).map(move |x: u32| lg($t, x)); $body }
                    13 => { let $it = vecu($lo, $n + 2).into_iter().map(move |x: u32| lg($t, x)).skip(2); $body }
                    14 => { let $it = vecu($lo, $n + 3).into_iter().take($n as usize).map(move |x: u32| lg($t, x)); $body }
                    15 => { let $it = arr9($lo).skip(9 - $n as usize).map(move |x: u32| lg($t, x)); $body }
                    16 => { let $it = vecd($lo, $n + 2).into_iter().skip(2).map(move |d: super::D| lg($t, d.0)); $body }
                    _ => { let $it = vecd($lo, $n + 1).into_iter().map(move |d: super::D| lg($t, d.0)).skip(1); $body }
                }
            };
        }

        /// The kinds that are DoubleEnded and ExactSize (no chain, filter
        /// or Range<u64>).
        macro_rules! side_de {
            ($k:expr, $lo:expr, $n:expr, $t:expr, |$it:ident| $body:expr) => {
                match $k {
                    0 => { let $it = rng($lo, $lo + $n); $body }
                    1 => { let $it = rng($lo, $lo + $n).map(move |x: u32| lg($t, x)); $body }
                    2 => { let d = vecu($lo, $n); let $it = sl(&d).map(move |x: &u32| lg($t, *x)); $body }
                    3 => { let $it = vecu($lo, $n).into_iter().map(move |x: u32| lg($t, x)); $body }
                    4 => { let $it = vecd($lo, $n).into_iter().map(move |d: super::D| lg($t, d.0)); $body }
                    5 => { let $it = rng($lo, $lo + $n).map(move |x: u32| lg($t, x)).enumerate().map(|p: (usize, u32)| p.1 + p.0 as u32); $body }
                    6 => { let $it = rng($lo, $lo + $n + 2).map(move |x: u32| lg($t, x)).skip(2); $body }
                    7 => { let $it = rng($lo, $lo + $n + 2).map(move |x: u32| lg($t, x)).take($n as usize); $body }
                    // (no Copied: std-lite's isn't DoubleEnded, G10)
                    8 => { let d = vecu($lo, $n + 1); let $it = sl(&d).map(move |x: &u32| lg($t, *x)).skip(1); $body }
                    // G123
                    9 => { let $it = vecu($lo, $n + 2).into_iter().skip(2).map(move |x: u32| lg($t, x)); $body }
                    10 => { let $it = arr9($lo).skip(9 - $n as usize).map(move |x: u32| lg($t, x)); $body }
                    _ => { let $it = vecd($lo, $n + 2).into_iter().skip(2).map(move |d: super::D| lg($t, d.0)); $body }
                }
            };
        }

        pub fn consume<A: Iterator<Item = u32>, B: Iterator<Item = u32>>(c: u32, a: A, b: B) -> String {
            let mut z = a.zip(b);
            let r = match c {
                0 => {
                    let mut s = String::new();
                    while let Some(p) = z.next() {
                        s.push_str(&format!("{:?}", p));
                    }
                    s
                }
                1 => format!("{:?}", z.nth(1)),
                2 => format!("{:?}", z.nth(5)),
                3 => format!("{:?}", z.last()),
                4 => format!("{}", z.fold(0, |s: u32, p: (u32, u32)| s + p.0 * 10 + p.1)),
                5 => format!("{}", z.count()),
                6 => {
                    z.for_each(|p: (u32, u32)| super::log(format!("p{}:{}", p.0, p.1)));
                    String::new()
                }
                7 => format!("{}", z.map(|p: (u32, u32)| p.0 + p.1).sum::<u32>()),
                8 => format!("{:?}", z.map(|p: (u32, u32)| p.0 + p.1).max()),
                9 => format!("{:?}", z.collect::<Vec<(u32, u32)>>()),
                10 => {
                    let x = z.next();
                    format!("{:?} {:?}", x, z.size_hint())
                }
                11 => format!("{}", z.map(|p: (u32, u32)| p.0).count()),
                12 => format!("{}", z.enumerate().count()),
                13 => format!("{}", z.filter(|p: &(u32, u32)| p.0 % 2 == 0).count()),
                14 => format!("{:?}", z.position(|p: (u32, u32)| p.1 == 99)),
                15 => format!("{}", z.skip(1).count()),
                _ => format!("{:?}", z.min()),
            };
            format!("{} [{}]", r, super::take_log())
        }

        pub fn consume_back<A: DoubleEndedIterator<Item = u32> + ExactSizeIterator, B: DoubleEndedIterator<Item = u32> + ExactSizeIterator>(c: u32, a: A, b: B) -> String {
            let mut z = a.zip(b);
            let r = match c {
                0 => {
                    let x = z.next_back();
                    let y = z.next_back();
                    format!("{:?} {:?} {:?}", x, y, z.size_hint())
                }
                1 => format!("{:?}", z.rev().next()),
                2 => {
                    let x = z.next();
                    let y = z.next_back();
                    let w = z.next();
                    format!("{:?} {:?} {:?}", x, y, w)
                }
                3 => {
                    while z.next().is_some() {}
                    format!("{:?}", z.next_back())
                }
                _ => format!("{}", z.rev().count()),
            };
            format!("{} [{}]", r, super::take_log())
        }

        pub fn zip_runs() -> Vec<String> {
            let mut out = Vec::new();
            let lens = [0u32, 3, 7];
            // (kinds 4, 16, 17 and back 4 and 11 have non-Copy items: until
            // rsc can tell, std-lite takes every vec IntoIter's items as
            // Copy, G123; G125's is_copy makes them exact)
            let skip = |k: u32, back: bool| !super::NONCOPY_EXACT && (k == 4 || if back { k == 11 } else { k >= 16 });
            for ka in 0..18u32 {
                for kb in 0..18u32 {
                    if skip(ka, false) || skip(kb, false) {
                        continue;
                    }
                    for la in lens {
                        for lb in lens {
                            for c in 0..17u32 {
                                let r = side!(ka, 1, la, 'a', |a| side!(kb, 10, lb, 'b', |b| consume(c, a, b)));
                                out.push(format!("{} {} {} {} {}: {} end[{}]", ka, kb, la, lb, c, r, super::take_log()));
                            }
                            if ka < 12 && kb < 12 && !skip(ka, true) && !skip(kb, true) {
                                for c in 0..5u32 {
                                    let r = side_de!(ka, 1, la, 'a', |a| side_de!(kb, 10, lb, 'b', |b| consume_back(c, a, b)));
                                    out.push(format!("{} {} {} {} back{}: {} end[{}]", ka, kb, la, lb, c, r, super::take_log()));
                                }
                            }
                        }
                    }
                }
            }
            // Z's repro
            let r = rng(1, 8).map(|x: u32| lg('f', x)).zip(rng(10, 13)).count();
            out.push(format!("repro {} [{}]", r, super::take_log()));
            out
        }

        pub fn consume1<I: Iterator<Item = u32>>(c: u32, it: I) -> String {
            let mut it = it;
            let r = match c {
                0 => {
                    let mut s = String::new();
                    while let Some(x) = it.next() {
                        s.push_str(&format!("{} ", x));
                    }
                    s
                }
                1 => format!("{}", it.count()),
                2 => format!("{}", it.fold(0, |s: u32, x: u32| s * 3 + x)),
                3 => format!("{}", it.sum::<u32>()),
                4 => format!("{:?}", it.last()),
                5 => {
                    it.for_each(|x: u32| super::log(format!("e{}", x)));
                    String::new()
                }
                6 => format!("{:?}", it.collect::<Vec<u32>>()),
                7 => format!("{:?}", it.size_hint()),
                8 => format!("{:?}", it.min()),
                9 => format!("{:?} {:?}", it.nth(1), it.next()),
                10 => format!("{:?}", it.position(|x: u32| x % 4 == 0)),
                11 => format!("{}", it.map(|x: u32| x + 1).count()),
                12 => format!("{}", it.enumerate().count()),
                13 => format!("{}", it.filter(|x: &u32| x % 2 == 1).count()),
                14 => format!("{}", it.skip(1).count()),
                _ => format!("{:?}", it.max()),
            };
            format!("{} [{}]", r, super::take_log())
        }

        /// G130: Take over a Skip (and over a Zip, a Map) of each side
        /// kind, the skip and the take around its length, every consumer:
        /// core's Take fold over a TrustedRandomAccess takes min(n, size)
        /// items by index, so a Skip past its end runs no skipped prefix.
        pub fn take_runs() -> Vec<String> {
            let mut out = Vec::new();
            let skip = |k: u32| !super::NONCOPY_EXACT && (k == 4 || k >= 16);
            for k in 0..18u32 {
                if skip(k) {
                    continue;
                }
                for n in [0u32, 3, 7] {
                    for sk in [0usize, 2, 3, 7, 8] {
                        for m in [0usize, 2, 3, 9] {
                            for shape in 0..4u32 {
                                for c in 0..16u32 {
                                    let r = side!(k, 1, n, 'a', |a| match shape {
                                        0 => consume1(c, a.skip(sk).take(m)),
                                        1 => consume1(c, a.take(m).skip(sk)),
                                        2 => consume1(c, a.skip(sk).map(move |x: u32| lg('m', x)).take(m)),
                                        _ => {
                                            let d = vecu(20, 2 + sk as u32 % 3);
                                            consume1(c, a.skip(sk).zip(sl(&d).map(move |x: &u32| lg('b', *x))).map(|p: (u32, u32)| p.0 + p.1).take(m))
                                        }
                                    });
                                    out.push(format!("{} {} {} {} {} {}: {} end[{}]", k, n, sk, m, shape, c, r, super::take_log()));
                                }
                            }
                        }
                    }
                }
            }
            // Z's repro (found/wrong-output-skip-take-past-end)
            let d = vecu(1, 3);
            let r = sl(&d).map(|x: &u32| lg('f', *x)).skip(5).take(5).count();
            out.push(format!("repro {} [{}]", r, super::take_log()));
            out
        }
    };
}

/// G99: StepBy under each adapter (and over `take(t).rev()`, whose
/// `nth_back` past the end drains the rest, as core's), with each
/// consumer: the pulls and calls must be core's (its fold/try_fold paths).
macro_rules! chains {
    () => {
        macro_rules! cons {
            ($it:expr, $w:expr, $k:expr, $u:expr) => {{
                let mut it = $it;
                let k = $k;
                match $w {
                    0 => format!("{:?}", it.count()),
                    1 => format!("{:?}", it.last()),
                    2 => format!("{:?}", it.any(|x| !not_k(&x, k))),
                    3 => format!("{:?}", it.all(|x| not_k(&x, k))),
                    4 => format!("{:?}", it.find(|x| !not_k(x, k))),
                    5 => format!("{:?}", it.position(|x| !not_k(&x, k))),
                    6 => format!("{:?}", it.find_map(|x| if not_k(&x, k) { None } else { Some(x.id) })),
                    7 => format!("{:?}", it.fold(0u32, |a, x| a + x.id)),
                    8 => {
                        it.for_each(|x| super::log(format!("e{}", x.id)));
                        format!("()")
                    }
                    9 => format!("{:?}", it.max_by_key(|x| {
                        super::log(format!("k{}", x.id));
                        x.k
                    })),
                    10 => format!("{:?}", it.min_by_key(|x| {
                        super::log(format!("k{}", x.id));
                        x.k
                    })),
                    11 => format!("{:?}", it.nth($u)),
                    12 => format!("{:?}", it.try_fold(0u32, |a, x| if a > 300 { None } else { Some(a + x.id) })),
                    _ => {
                        let v: Vec<u32> = it.map(|x| x.id).collect();
                        format!("{:?}", v.len())
                    }
                }
            }};
        }

        fn lr(x: &super::K) -> &super::K {
            super::log(format!("r{}", x.id));
            x
        }

        fn m(x: super::K) -> super::K {
            super::log(format!("m{}", x.id));
            x
        }

        pub fn chain_run(shape: u32, w: u32, seed: u64) -> std::vec::Vec<std::string::String> {
            let mut r = super::Rng(seed);
            let n = r.below(7) as usize;
            let a = super::keys(&mut r, n, 1);
            let nb = r.below(3) as usize;
            let b = super::keys(&mut r, nb, 101);
            let k = r.below(4) as i32;
            let t = r.below(n as u64 + 2) as usize;
            let st = 1 + r.below(3) as usize;
            let u = r.below(3) as usize;
            let mut out = std::vec::Vec::new();
            super::take_log();
            {
                let p = Probe::new("p", &a);
                let q = Probe::new("q", &b);
                let s = match shape {
                    0 => cons!(p.map(m).take(t).rev().step_by(st), w, k, u),
                    1 => cons!(p.map(m).take(t).rev().step_by(st).take(u + 1), w, k, u),
                    2 => cons!(p.take(t).rev().step_by(st).filter(|x| not_k(x, k)), w, k, u),
                    3 => cons!(p.take(t).rev().step_by(st).skip_while(|x| not_k(x, k)), w, k, u),
                    4 => cons!(p.take(t).rev().step_by(st).take_while(|x| not_k(x, k)), w, k, u),
                    5 => cons!(p.take(t).rev().step_by(st).peekable(), w, k, u),
                    6 => cons!(p.take(t).rev().step_by(st).chain(q), w, k, u),
                    7 => cons!(p.take(t).rev().step_by(st).enumerate().map(|(i, x)| super::K { k: x.k, id: x.id + 1000 * i as u32 }), w, k, u),
                    8 => cons!(p.take(t).rev().step_by(st).skip(u), w, k, u),
                    9 => cons!(p.take(t).rev().step_by(st).inspect(|x| super::log(format!("i{}", x.id))).filter_map(|x| if x.k != 3 { Some(x) } else { None }), w, k, u),
                    10 => cons!(q.chain(p.take(t).rev()).step_by(st), w, k, u),
                    11 => cons!(p.take(t).rev().step_by(st).map(m).filter(|x| not_k(x, k)).take(u + 1), w, k, u),
                    12 => cons!(p.take(t).step_by(st).rev(), w, k, u),
                    13 => cons!(p.map(m).skip(u).take(t).rev(), w, k, u),
                    14 => cons!(q.chain(p.take(t)).rev(), w, k, u),
                    15 => cons!(p.take(t).skip(u).rev().step_by(st), w, k, u),
                    16 => cons!(p.take(t).rev().skip(u).rev().step_by(st), w, k, u),
                    17 => cons!(p.take(t).enumerate().rev().map(|(i, x)| super::K { k: x.k, id: x.id + 1000 * i as u32 }), w, k, u),
                    18 => cons!(q.chain(p.take(t).rev()).rev().step_by(st), w, k, u),
                    19 => cons!(p.take(t).rev().take(u + 1).rev(), w, k, u),
                    20 => cons!(kit(&a).map(lr).take(t).rev().copied().step_by(st), w, k, u),
                    21 => cons!(kit(&a).map(lr).cloned().rev().skip(u), w, k, u),
                    22 => cons!(kit(&a).map(lr).copied().rev().filter(|x| not_k(x, k)), w, k, u),
                    _ => {
                        let mut it = p.take(t).rev().step_by(st);
                        let c = it.by_ref().take(u).count();
                        format!("{} {}", c, cons!(it, w, k, u))
                    }
                };
                out.push(format!("{} [{}]", s, super::take_log()));
            }
            out.push(format!("end [{}]", super::take_log()));
            out
        }
    };
}

/// Over core's and std's.
mod c {
    use std::collections::HashMap;
    scenarios!();
    chains!();

    pub fn rng(a: u32, b: u32) -> std::ops::Range<u32> {
        a..b
    }
    pub fn rng64(a: u64, b: u64) -> std::ops::Range<u64> {
        a..b
    }
    pub fn sl(v: &[u32]) -> std::slice::Iter<'_, u32> {
        v.iter()
    }
    pub fn kit(v: &[super::K]) -> std::slice::Iter<'_, super::K> {
        v.iter()
    }
    zips!();
    pub fn arr9(lo: u32) -> std::array::IntoIter<u32, 9> {
        [lo, lo + 1, lo + 2, lo + 3, lo + 4, lo + 5, lo + 6, lo + 7, lo + 8].into_iter()
    }
}

/// Over std-lite's: its traits, Option, Result, Vec, HashMap and the slice
/// methods shadow the prelude's.
mod s {
    #[allow(unused_imports)]
    use stdlite::iter::{DoubleEndedIterator, ExactSizeIterator, FromIterator, Iterator};
    use stdlite::collections::HashMap;
    use stdlite::option::Option::{self, None, Some};
    use stdlite::result::Result::{self, Err, Ok};
    #[allow(unused_imports)]
    use stdlite::slice::SliceExt;
    use stdlite::vec::Vec;
    #[allow(unused_imports)]
    use stdlite::iter::IntoIterator;
    scenarios!();
    chains!();

    pub fn rng(a: u32, b: u32) -> stdlite::iter::Range<u32> {
        stdlite::iter::Range { start: a, end: b }
    }
    pub fn rng64(a: u64, b: u64) -> stdlite::iter::Range<u64> {
        stdlite::iter::Range { start: a, end: b }
    }
    pub fn sl(v: &[u32]) -> stdlite::slice::Iter<'_, u32> {
        stdlite::slice::SliceExt::iter(v)
    }
    pub fn kit(v: &[super::K]) -> stdlite::slice::Iter<'_, super::K> {
        stdlite::slice::SliceExt::iter(v)
    }
    zips!();
    /// rsc lowers an array's by-value into_iter to vec::IntoIter's.
    pub fn arr9(lo: u32) -> stdlite::vec::IntoIter<u32> {
        IntoIterator::into_iter(vecu(lo, 9))
    }
}

/// G123: false until rsc can tell a Copy T (vec::IntoIter's TRA).
const NONCOPY_EXACT: bool = false;

fn main() {
    let mut n = 0;
    for which in 0..25 {
        for seed in 0..400u64 {
            let a = c::run(which, seed);
            let b = s::run(which, seed);
            assert_eq!(a, b, "scenario {} seed {}", which, seed);
            n += 1;
        }
    }
    // G99: StepBy's fold and try_fold, through every adapter
    for shape in 0..24 {
        for w in 0..14 {
            for seed in 0..60u64 {
                let a = c::chain_run(shape, w, seed);
                let b = s::chain_run(shape, w, seed);
                assert_eq!(a, b, "chain {} consumer {} seed {}", shape, w, seed);
                n += 1;
            }
        }
    }
    // sort_by's comparisons, up to 20 elements (rustc's insertion sort),
    // and its order for longer slices; a ZST is never compared
    let mut r = Rng(7);
    for len in 0..=40usize {
        for _ in 0..20 {
            let v = keys(&mut r, len, 0);
            let mut x = v.clone();
            x.sort_by(cmp_logged);
            let lx = take_log();
            let mut y = stdlite::vec::Vec::new();
            for e in &v {
                y.push(*e);
            }
            stdlite::slice::SliceExt::sort_by(y.as_mut_slice(), cmp_logged);
            let ly = take_log();
            let ix: Vec<u32> = x.iter().map(|e| e.id).collect();
            let iy: Vec<u32> = y.as_slice().iter().map(|e| e.id).collect();
            assert_eq!(ix, iy, "sort_by order, len {}", len);
            if len <= 20 {
                assert_eq!(lx, ly, "sort_by comparisons, len {}", len);
            }
            n += 1;
        }
    }
    let mut u = vec![(); 5];
    u.sort_by(|_, _| {
        log(format!("zst"));
        std::cmp::Ordering::Less
    });
    let mut su = stdlite::vec::Vec::new();
    for _ in 0..5 {
        su.push(());
    }
    stdlite::slice::SliceExt::sort_by(su.as_mut_slice(), |_: &(), _: &()| {
        log(format!("zst"));
        std::cmp::Ordering::Less
    });
    assert_eq!(take_log(), "");
    // Zip's laziness
    let (a, b) = (c::zip_runs(), s::zip_runs());
    assert_eq!(a.len(), b.len());
    for i in 0..a.len() {
        assert_eq!(a[i], b[i], "zip case {}", i);
        n += 1;
    }
    // G130: Take's fold over a TrustedRandomAccess
    let (a, b) = (c::take_runs(), s::take_runs());
    assert_eq!(a.len(), b.len());
    for i in 0..a.len() {
        assert_eq!(a[i], b[i], "take case {}", i);
        n += 1;
    }
    println!("closure_check: {} cases", n);
}
