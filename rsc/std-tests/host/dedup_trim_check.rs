// Host-only: G66's dedup_by/dedup_by_key, G72's sort_unstable_by and
// _by_key, G67's trim_start_matches/trim_end_matches and
// next_power_of_two/checked_next_power_of_two against core's and alloc's,
// by path: the results and every closure call (its arguments, in order).
// Built and run by ../run.sh.
use stdlite::num::UnsignedExt;
use stdlite::option::Option as SOption;
use stdlite::slice::SliceExt;
use stdlite::str::StrExt;
use stdlite::string::String as SString;
use stdlite::vec::Vec as SVec;

fn o<T>(x: SOption<T>) -> Option<T> {
    match x {
        SOption::Some(v) => Some(v),
        SOption::None => None,
    }
}

fn svec(v: &[u8]) -> SVec<u8> {
    let mut s = SVec::new();
    for x in v {
        s.push(*x);
    }
    s
}

fn back(v: &SVec<u8>) -> Vec<u8> {
    let mut r = Vec::new();
    for i in 0..v.len() {
        r.push(v[i]);
    }
    r
}

/// Every sequence over 0..k of length n, as a counter.
fn seqs(k: u8, n: usize) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    let total = (k as usize).pow(n as u32);
    for mut c in 0..total {
        let mut v = Vec::new();
        for _ in 0..n {
            v.push((c % k as usize) as u8);
            c /= k as usize;
        }
        out.push(v);
    }
    out
}

fn dedup() -> usize {
    let mut n = 0;
    for len in 0..=7 {
        for v in seqs(4, len) {
            // dedup_by: the same calls, and the kept element mutated
            // through its &mut (bit 7 toggled on each repeat)
            let (mut la, mut lb) = (Vec::new(), Vec::new());
            let mut a = svec(&v);
            a.dedup_by(|x: &mut u8, y: &mut u8| {
                la.push((*x, *y));
                let same = (*x & 0x7F) / 2 == (*y & 0x7F) / 2;
                if same {
                    *y ^= 0x80;
                }
                same
            });
            let mut b = v.clone();
            b.dedup_by(|x: &mut u8, y: &mut u8| {
                lb.push((*x, *y));
                let same = (*x & 0x7F) / 2 == (*y & 0x7F) / 2;
                if same {
                    *y ^= 0x80;
                }
                same
            });
            assert_eq!((back(&a), &la), (b, &lb), "dedup_by {:?}", v);
            // dedup_by_key: the key's calls, this element's first
            let (mut la, mut lb) = (Vec::new(), Vec::new());
            let mut a = svec(&v);
            a.dedup_by_key(|x: &mut u8| {
                la.push(*x);
                *x % 3
            });
            let mut b = v.clone();
            b.dedup_by_key(|x: &mut u8| {
                lb.push(*x);
                *x % 3
            });
            assert_eq!((back(&a), &la), (b, &lb), "dedup_by_key {:?}", v);
            let mut a = svec(&v);
            a.dedup();
            let mut b = v.clone();
            b.dedup();
            assert_eq!(back(&a), b);
            n += 3;
        }
    }
    n
}

fn sorts() -> usize {
    let mut n = 0;
    let mut seed = 12345u32;
    for len in 0..=20 {
        for _ in 0..300 {
            // (key, id): ties on the key show the order kept
            let mut v = Vec::new();
            for id in 0..len {
                seed = seed.wrapping_mul(1103515245).wrapping_add(12345);
                v.push(((seed >> 16) % 5, id));
            }
            let (mut la, mut lb) = (Vec::new(), Vec::new());
            let mut a = v.clone();
            SliceExt::sort_unstable_by(&mut a[..], |x: &(u32, usize), y: &(u32, usize)| {
                la.push((*x, *y));
                y.0.cmp(&x.0)
            });
            let mut b = v.clone();
            b.sort_unstable_by(|x, y| {
                lb.push((*x, *y));
                y.0.cmp(&x.0)
            });
            assert_eq!((&a, &la), (&b, &lb), "sort_unstable_by {:?}", v);
            let (mut la, mut lb) = (Vec::new(), Vec::new());
            let mut a = v.clone();
            SliceExt::sort_unstable_by_key(&mut a[..], |x: &(u32, usize)| {
                la.push(*x);
                x.0
            });
            let mut b = v.clone();
            b.sort_unstable_by_key(|x| {
                lb.push(*x);
                x.0
            });
            assert_eq!((&a, &la), (&b, &lb), "sort_unstable_by_key {:?}", v);
            n += 2;
        }
    }
    // longer: sorted by the key, as core's (ties may order differently)
    for len in [21, 40, 100] {
        let mut v: Vec<u32> = Vec::new();
        for _ in 0..len {
            seed = seed.wrapping_mul(1103515245).wrapping_add(12345);
            v.push((seed >> 16) % 50);
        }
        let mut a = v.clone();
        SliceExt::sort_unstable_by(&mut a[..], |x: &u32, y: &u32| y.cmp(x));
        let mut b = v.clone();
        b.sort_unstable_by(|x, y| y.cmp(x));
        assert_eq!(a, b);
        n += 1;
    }
    n
}

fn trims() -> usize {
    let mut n = 0;
    let pool = ["", "a", "b", "ab", "ba", "aab", "abab", "é", "aé", "éa", "a€a", "🦀ab🦀", "  x ", "abba"];
    let pats = ["", "a", "b", "ab", "ba", "aa", "é", "€a", "🦀", "abab"];
    for i in 0..pool.len() {
        for j in 0..pool.len() {
            let s = format!("{}{}", pool[i], pool[j]);
            let s = s.as_str();
            for p in pats {
                assert_eq!(StrExt::trim_start_matches(s, p), s.trim_start_matches(p), "{:?} {:?}", s, p);
                assert_eq!(StrExt::trim_end_matches(s, p), s.trim_end_matches(p), "{:?} {:?}", s, p);
                let sp = SString::from(p);
                assert_eq!(StrExt::trim_start_matches(s, &sp), s.trim_start_matches(p));
                assert_eq!(StrExt::trim_end_matches(s, &p), s.trim_end_matches(&p));
                n += 4;
            }
            for c in ['a', 'b', 'é', '🦀', ' ', 'x'] {
                assert_eq!(StrExt::trim_start_matches(s, c), s.trim_start_matches(c), "{:?} {:?}", s, c);
                assert_eq!(StrExt::trim_end_matches(s, c), s.trim_end_matches(c), "{:?} {:?}", s, c);
                n += 2;
            }
        }
    }
    n
}

macro_rules! pow2 {
    ($t:ty, $vals:expr) => {{
        let mut n = 0;
        for x in $vals {
            let x = x as $t;
            let c = x.checked_next_power_of_two();
            assert_eq!(o(UnsignedExt::checked_next_power_of_two(x)), c, "{} {}", stringify!($t), x);
            if let Some(p) = c {
                assert_eq!(UnsignedExt::next_power_of_two(x), p);
            }
            n += 1;
        }
        n
    }};
}

fn pow2s() -> usize {
    let mut edges: Vec<u64> = vec![0, 1, 2, 3, 4, 5, 7, 8, 9];
    for k in 4..64 {
        let p = 1u64 << k;
        edges.extend([p - 1, p, p + 1]);
    }
    edges.push(u64::MAX);
    let mut n = pow2!(u8, 0..=255u32) + pow2!(u16, 0..=65535u32);
    n += pow2!(u32, edges.iter().copied().filter(|x| *x <= u32::MAX as u64));
    n += pow2!(usize, edges.iter().copied());
    n += pow2!(u64, edges.iter().copied());
    n
}

fn main() {
    let n = dedup() + sorts() + trims() + pow2s();
    println!("dedup_trim_check: {} cases", n);
}
