// Host-only: G68's integer bit methods, G96's to/from_*_bytes (std/num.rs's
// IntExt and SignedExt) and G97's binary_search_by, binary_search_by_key
// and partition_point (std/slice.rs) against core's, by path: every 8- and
// 16-bit value, edges and random values of the wider types, every shift
// count past the width; the searches' every closure call. Built and run
// by ../run.sh.
use stdlite::num::{IntExt, SignedExt};
use stdlite::option::Option as SOption;
use stdlite::result::Result as SResult;
use stdlite::slice::SliceExt;

fn o<T>(x: SOption<T>) -> Option<T> {
    match x {
        SOption::Some(v) => Some(v),
        SOption::None => None,
    }
}

fn r<T, E>(x: SResult<T, E>) -> Result<T, E> {
    match x {
        SResult::Ok(v) => Ok(v),
        SResult::Err(e) => Err(e),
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

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        self.0 ^ (self.0 >> 29)
    }
}

macro_rules! common {
    ($t:ty, $x:expr) => {{
        let x: $t = $x;
        let w = <$t>::BITS;
        assert_eq!(IntExt::count_zeros(x), x.count_zeros(), "{} count_zeros {}", stringify!($t), x);
        assert_eq!(IntExt::leading_ones(x), x.leading_ones(), "{} leading_ones {}", stringify!($t), x);
        assert_eq!(IntExt::trailing_ones(x), x.trailing_ones(), "{} trailing_ones {}", stringify!($t), x);
        assert_eq!(IntExt::swap_bytes(x), x.swap_bytes(), "{} swap_bytes {}", stringify!($t), x);
        assert_eq!(IntExt::reverse_bits(x), x.reverse_bits(), "{} reverse_bits {}", stringify!($t), x);
        assert_eq!(IntExt::wrapping_neg(x), x.wrapping_neg());
        assert_eq!(o(IntExt::checked_neg(x)), x.checked_neg(), "{} checked_neg {}", stringify!($t), x);
        assert_eq!(o(IntExt::checked_ilog2(x)), x.checked_ilog2(), "{} checked_ilog2 {}", stringify!($t), x);
        assert_eq!(o(IntExt::checked_ilog10(x)), x.checked_ilog10(), "{} checked_ilog10 {}", stringify!($t), x);
        assert_eq!(panic_msg(|| IntExt::ilog2(x)), panic_msg(|| x.ilog2()));
        assert_eq!(panic_msg(|| IntExt::ilog10(x)), panic_msg(|| x.ilog10()));
        assert_eq!(panic_msg(|| IntExt::isqrt(x)), panic_msg(|| x.isqrt()), "{} isqrt {}", stringify!($t), x);
        if let Ok(q) = std::panic::catch_unwind(|| x.isqrt()) {
            assert_eq!(IntExt::isqrt(x), q, "{} isqrt {}", stringify!($t), x);
        }
        for n in [0, 1, 3, w / 2, w - 1, w, w + 1, w + 7, 2 * w + 3] {
            assert_eq!(IntExt::rotate_left(x, n), x.rotate_left(n), "{} rotate_left {} {}", stringify!($t), x, n);
            assert_eq!(IntExt::rotate_right(x, n), x.rotate_right(n), "{} rotate_right {} {}", stringify!($t), x, n);
            assert_eq!(IntExt::wrapping_shl(x, n), x.wrapping_shl(n), "{} wrapping_shl {} {}", stringify!($t), x, n);
            assert_eq!(IntExt::wrapping_shr(x, n), x.wrapping_shr(n), "{} wrapping_shr {} {}", stringify!($t), x, n);
            assert_eq!(o(IntExt::checked_shl(x, n)), x.checked_shl(n));
            assert_eq!(o(IntExt::checked_shr(x, n)), x.checked_shr(n));
        }
        assert_eq!(IntExt::to_le_bytes(x), x.to_le_bytes());
        assert_eq!(IntExt::to_be_bytes(x), x.to_be_bytes());
        assert_eq!(IntExt::to_ne_bytes(x), x.to_ne_bytes());
        let (le, be) = (x.to_le_bytes(), x.to_be_bytes());
        assert_eq!(<$t as IntExt>::from_le_bytes(le), <$t>::from_le_bytes(le));
        assert_eq!(<$t as IntExt>::from_be_bytes(be), <$t>::from_be_bytes(be));
        assert_eq!(<$t as IntExt>::from_ne_bytes(le), <$t>::from_ne_bytes(le));
        assert_eq!(<$t as IntExt>::from_be_bytes(le), <$t>::from_be_bytes(le));
        1
    }};
}

macro_rules! signed {
    ($t:ty, $x:expr) => {{
        let x: $t = $x;
        assert_eq!(SignedExt::unsigned_abs(x), x.unsigned_abs(), "{} unsigned_abs {}", stringify!($t), x);
        common!($t, x)
    }};
}

fn ints() -> usize {
    let mut n = 0;
    for v in 0..=255u8 {
        n += common!(u8, v) + signed!(i8, v as i8);
    }
    for v in 0..=65535u16 {
        n += common!(u16, v) + signed!(i16, v as i16);
    }
    let mut rng = Rng(3);
    let mut wide: Vec<u64> = vec![0, 1, 2, 3, 9, 10, 99, 100, 255, 256, 65535, 65536];
    for k in 0..64 {
        wide.extend([1u64 << k, (1u64 << k) - 1, !(1u64 << k)]);
    }
    for _ in 0..3000 {
        wide.push(rng.next());
        wide.push(rng.next() >> (rng.next() % 64));
    }
    for &v in &wide {
        n += common!(u32, v as u32) + signed!(i32, v as i32);
        n += common!(u64, v) + signed!(i64, v as i64);
        n += common!(usize, v as usize) + signed!(isize, v as isize);
    }
    n
}

fn searches() -> usize {
    let mut n = 0;
    for len in 0..12usize {
        // sorted with repeats: 0, 0, 2, 2, 4, ..
        let v: Vec<u32> = (0..len as u32).map(|i| i / 2 * 2).collect();
        for k in 0..=len as u32 + 1 {
            let (mut la, mut lb) = (Vec::new(), Vec::new());
            let a = r(SliceExt::binary_search_by(&v[..], |x: &u32| {
                la.push(*x);
                x.cmp(&k)
            }));
            let b = v.binary_search_by(|x| {
                lb.push(*x);
                x.cmp(&k)
            });
            assert_eq!((a, &la), (b, &lb), "binary_search_by {:?} {}", v, k);
            let pairs: Vec<(u32, &str)> = v.iter().map(|x| (*x, "p")).collect();
            let a = r(SliceExt::binary_search_by_key(&pairs[..], &k, |p: &(u32, &str)| p.0));
            assert_eq!(a, pairs.binary_search_by_key(&k, |p| p.0));
            let (mut la, mut lb) = (Vec::new(), Vec::new());
            let a = SliceExt::partition_point(&v[..], |x: &u32| {
                la.push(*x);
                *x < k
            });
            let b = v.partition_point(|x| {
                lb.push(*x);
                *x < k
            });
            assert_eq!((a, &la), (b, &lb));
            n += 3;
        }
    }
    // a key borrowed from the element ('a)
    let names = ["ann", "bob", "cy"];
    let a = r(SliceExt::binary_search_by_key(&names[..], &"bob", |s: &&str| *s));
    assert_eq!(a, names.binary_search_by_key(&"bob", |s| *s));
    n + 1
}

fn main() {
    std::panic::set_hook(Box::new(|_| {}));
    let n = ints() + searches();
    println!("int_bits_check: {} cases", n);
}
