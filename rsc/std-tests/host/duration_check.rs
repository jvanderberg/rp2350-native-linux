// Host-only (std-tests/host style): G141's std::time::Duration, std-lite's
// against core's: Debug under 17 format specs, every op and constructor,
// Ord, Sum, the float conversions (by bits), and the panics' messages.
use core::time::Duration as C;
use std::panic::{catch_unwind, AssertUnwindSafe};
use stdlite::option::Option as LOpt;
use stdlite::time::Duration as L;

fn lc(d: L) -> C {
    C::new(d.as_secs(), d.subsec_nanos())
}
fn cl(d: C) -> L {
    L::new(d.as_secs(), d.subsec_nanos())
}
fn lo(o: LOpt<L>) -> Option<C> {
    match o {
        LOpt::Some(d) => Some(lc(d)),
        LOpt::None => None,
    }
}
fn msg<T>(r: std::thread::Result<T>) -> Result<T, String> {
    r.map_err(|e| e.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| e.downcast_ref::<String>().cloned()).unwrap_or_default())
}

macro_rules! specs {
    ($c:expr, $l:expr, $n:ident) => {{
        let (c, l) = ($c, $l);
        let pairs = [
            (format!("{:?}", c), format!("{:?}", l).to_string()),
            (format!("{:.0?}", c), format!("{:.0?}", l).to_string()),
            (format!("{:.1?}", c), format!("{:.1?}", l).to_string()),
            (format!("{:.2?}", c), format!("{:.2?}", l).to_string()),
            (format!("{:.3?}", c), format!("{:.3?}", l).to_string()),
            (format!("{:.8?}", c), format!("{:.8?}", l).to_string()),
            (format!("{:.9?}", c), format!("{:.9?}", l).to_string()),
            (format!("{:.12?}", c), format!("{:.12?}", l).to_string()),
            (format!("{:12?}", c), format!("{:12?}", l).to_string()),
            (format!("{:>12?}", c), format!("{:>12?}", l).to_string()),
            (format!("{:^13?}", c), format!("{:^13?}", l).to_string()),
            (format!("{:*^14.2?}", c), format!("{:*^14.2?}", l).to_string()),
            (format!("{:é>9.1?}", c), format!("{:é>9.1?}", l).to_string()),
            (format!("{:+?}", c), format!("{:+?}", l).to_string()),
            (format!("{:+10.1?}", c), format!("{:+10.1?}", l).to_string()),
            (format!("{:3?}", c), format!("{:3?}", l).to_string()),
            (format!("{:#?}", c), format!("{:#?}", l).to_string()),
        ];
        for (a, b) in pairs.iter() {
            assert_eq!(a.as_str(), b.as_str(), "Debug of {:?}", c);
            $n += 1;
        }
    }};
}

fn main() {
    let mut vals: Vec<C> = vec![
        C::ZERO, C::from_nanos(1), C::from_nanos(999), C::from_nanos(1000), C::from_nanos(1500), C::from_nanos(2500),
        C::from_nanos(999_999), C::from_millis(1), C::from_nanos(1_000_500), C::from_nanos(1_500_000), C::from_nanos(2_500_000),
        C::from_secs(1), C::new(1, 500_000_000), C::new(2, 500_000_000), C::new(0, 999_999_999), C::new(9, 999_999_999),
        C::new(3, 50), C::new(3, 5_000_000), C::new(u64::MAX, 999_999_999), C::new(u64::MAX, 0), C::new(u64::MAX - 1, 999_500_000),
        C::from_millis(9_999_996), C::from_micros(123_456), C::from_secs(3600),
    ];
    let mut x: u64 = 0x9E37_79B9_7F4A_7C15;
    for _ in 0..400 {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        let secs = match x % 4 { 0 => 0, 1 => x >> 59, 2 => x >> 40, _ => x };
        vals.push(C::new(secs, ((x >> 3) % 1_000_000_000) as u32));
    }
    let (mut fmt_n, mut op_n) = (0, 0);
    std::panic::set_hook(Box::new(|_| {}));
    for &c in &vals {
        let l = cl(c);
        specs!(c, l, fmt_n);
        assert_eq!((c.as_secs(), c.subsec_millis(), c.subsec_micros(), c.subsec_nanos(), c.is_zero()), (l.as_secs(), l.subsec_millis(), l.subsec_micros(), l.subsec_nanos(), l.is_zero()));
        assert_eq!(c.as_secs_f64().to_bits(), l.as_secs_f64().to_bits());
        assert_eq!(c.as_secs_f32().to_bits(), l.as_secs_f32().to_bits());
        for k in [0u32, 1, 2, 3, 7, 1000, 1_000_000_007, u32::MAX] {
            assert_eq!(c.checked_mul(k), lo(l.checked_mul(k)), "{:?} * {}", c, k);
            assert_eq!(c.checked_div(k), lo(l.checked_div(k)), "{:?} / {}", c, k);
            assert_eq!(c.saturating_mul(k), lc(l.saturating_mul(k)));
            assert_eq!(msg(catch_unwind(|| c * k)), msg(catch_unwind(AssertUnwindSafe(|| l * k))).map(lc));
            assert_eq!(msg(catch_unwind(|| c / k)), msg(catch_unwind(AssertUnwindSafe(|| l / k))).map(lc));
            op_n += 5;
        }
        for &d in vals.iter().step_by(7) {
            let m = cl(d);
            assert_eq!(c.checked_add(d), lo(l.checked_add(m)), "{:?} + {:?}", c, d);
            assert_eq!(c.checked_sub(d), lo(l.checked_sub(m)), "{:?} - {:?}", c, d);
            assert_eq!(c.saturating_add(d), lc(l.saturating_add(m)));
            assert_eq!(c.saturating_sub(d), lc(l.saturating_sub(m)));
            assert_eq!(c.abs_diff(d), lc(l.abs_diff(m)));
            assert_eq!(c.cmp(&d), l.cmp(&m));
            assert_eq!(c.partial_cmp(&d), l.partial_cmp(&m));
            assert_eq!(c == d, l == m);
            assert_eq!(msg(catch_unwind(|| c + d)), msg(catch_unwind(AssertUnwindSafe(|| l + m))).map(lc));
            assert_eq!(msg(catch_unwind(|| c - d)), msg(catch_unwind(AssertUnwindSafe(|| l - m))).map(lc));
            if !d.is_zero() {
                assert_eq!(c.div_duration_f64(d).to_bits(), l.div_duration_f64(m).to_bits(), "{:?} / {:?}", c, d);
                assert_eq!(c.div_duration_f32(d).to_bits(), l.div_duration_f32(m).to_bits());
            }
            op_n += 12;
        }
    }
    for n in [0u64, 1, 999, 1000, 999_999_999, 1_000_000_000, u64::MAX] {
        assert_eq!(C::from_secs(n), lc(L::from_secs(n)));
        assert_eq!(C::from_millis(n), lc(L::from_millis(n)));
        assert_eq!(C::from_micros(n), lc(L::from_micros(n)));
        assert_eq!(C::from_nanos(n), lc(L::from_nanos(n)));
        assert_eq!(msg(catch_unwind(|| C::from_mins(n))), msg(catch_unwind(|| L::from_mins(n))).map(lc));
        assert_eq!(msg(catch_unwind(|| C::from_hours(n))), msg(catch_unwind(|| L::from_hours(n))).map(lc));
        for ns in [0u32, 999_999_999, 1_000_000_000, 2_999_999_999, u32::MAX] {
            assert_eq!(msg(catch_unwind(|| C::new(n, ns))), msg(catch_unwind(|| L::new(n, ns))).map(lc), "new({}, {})", n, ns);
            op_n += 1;
        }
        op_n += 6;
    }
    // Sum, by value and by reference, with the nanos carry and the overflow panic
    let cs: Vec<C> = vals.iter().copied().filter(|d| d.as_secs() < 1 << 40).collect();
    let ls: stdlite::vec::Vec<L> = { let mut v = stdlite::vec::Vec::new(); for &d in &cs { v.push(cl(d)); } v };
    assert_eq!(cs.iter().sum::<C>(), lc(stdlite::iter::Sum::sum(stdlite::slice::SliceExt::iter(ls.as_slice()))));
    assert_eq!(cs.iter().copied().sum::<C>(), lc(stdlite::iter::Sum::sum(stdlite::iter::IntoIterator::into_iter(ls.clone()))));
    let many_c = vec![C::new(1, 999_999_999); 20_000_000 / 1000];
    let many_l: stdlite::vec::Vec<L> = { let mut v = stdlite::vec::Vec::new(); for &d in &many_c { v.push(cl(d)); } v };
    assert_eq!(many_c.iter().sum::<C>(), lc(stdlite::iter::Sum::sum(stdlite::slice::SliceExt::iter(many_l.as_slice()))));
    let big_c = [C::MAX, C::from_secs(1)];
    let big_l = [L::MAX, L::from_secs(1)];
    assert_eq!(msg(catch_unwind(|| big_c.iter().sum::<C>())), msg(catch_unwind(|| -> L { stdlite::iter::Sum::sum(stdlite::slice::SliceExt::iter(&big_l[..])) })).map(lc));
    assert_eq!(C::default(), lc(L::default()));
    assert_eq!((C::ZERO, C::MAX), (lc(L::ZERO), lc(L::MAX)));
    let _ = std::panic::take_hook();
    println!("{} Debug strings, {} ops agree over {} durations", fmt_n, op_n, vals.len());
    println!("e.g. {:?} {:.1?} {:>9?} {:+.3?} {:?}", L::new(3010, 547_000_000), L::from_millis(15_732), L::from_millis(40), L::from_nanos(1_500), L::MAX);
}
