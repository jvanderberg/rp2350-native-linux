// Host-only: std-lite's integer, float and char methods (3.6: num.rs's
// IntExt, SignedExt, UnsignedExt, FloatExt; str.rs's CharExt) against
// core's, by path. Every pair of 8-bit values, edge and random values for
// the wider types (each type as its own width: isize and usize are 64-bit
// here), panics compared by message, floats by bits, and every char.
// Built and run by ../run.sh.

use std::panic::{catch_unwind, AssertUnwindSafe};
use stdlite::num::{FloatExt, IntExt, SignedExt, UnsignedExt};
use stdlite::str::CharExt;

/// The value, or the panic's message.
fn res<T: std::fmt::Debug>(f: impl FnOnce() -> T) -> String {
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(v) => format!("{:?}", v),
        Err(e) => format!("panic: {}", e.downcast_ref::<String>().cloned().or(e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default()),
    }
}

fn o<T>(x: stdlite::option::Option<T>) -> Option<T> {
    match x {
        stdlite::option::Option::Some(v) => Some(v),
        stdlite::option::Option::None => None,
    }
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        self.0 ^ (self.0 >> 29)
    }
}

/// The two libraries' answers for one pair, method by method.
macro_rules! pair {
    ($t:ty, $a:expr, $b:expr, $n:expr) => {{
        let (a, b): ($t, $t) = ($a, $b);
        let e = |m: &str, x: String, y: String| assert_eq!(x, y, "{}::{}({}, {})", stringify!($t), m, a, b);
        e("checked_add", res(|| o(IntExt::checked_add(a, b))), res(|| a.checked_add(b)));
        e("checked_sub", res(|| o(IntExt::checked_sub(a, b))), res(|| a.checked_sub(b)));
        e("checked_mul", res(|| o(IntExt::checked_mul(a, b))), res(|| a.checked_mul(b)));
        e("checked_div", res(|| o(IntExt::checked_div(a, b))), res(|| a.checked_div(b)));
        e("checked_rem", res(|| o(IntExt::checked_rem(a, b))), res(|| a.checked_rem(b)));
        e("wrapping_add", res(|| IntExt::wrapping_add(a, b)), res(|| a.wrapping_add(b)));
        e("wrapping_sub", res(|| IntExt::wrapping_sub(a, b)), res(|| a.wrapping_sub(b)));
        e("wrapping_mul", res(|| IntExt::wrapping_mul(a, b)), res(|| a.wrapping_mul(b)));
        e("saturating_add", res(|| IntExt::saturating_add(a, b)), res(|| a.saturating_add(b)));
        e("saturating_sub", res(|| IntExt::saturating_sub(a, b)), res(|| a.saturating_sub(b)));
        e("saturating_mul", res(|| IntExt::saturating_mul(a, b)), res(|| a.saturating_mul(b)));
        e("overflowing_add", res(|| IntExt::overflowing_add(a, b)), res(|| a.overflowing_add(b)));
        e("overflowing_sub", res(|| IntExt::overflowing_sub(a, b)), res(|| a.overflowing_sub(b)));
        e("overflowing_mul", res(|| IntExt::overflowing_mul(a, b)), res(|| a.overflowing_mul(b)));
        e("div_euclid", res(|| IntExt::div_euclid(a, b)), res(|| a.div_euclid(b)));
        e("rem_euclid", res(|| IntExt::rem_euclid(a, b)), res(|| a.rem_euclid(b)));
        e("abs_diff", res(|| IntExt::abs_diff(a, b)), res(|| a.abs_diff(b)));
        e("count_ones", res(|| IntExt::count_ones(a)), res(|| a.count_ones()));
        e("leading_zeros", res(|| IntExt::leading_zeros(a)), res(|| a.leading_zeros()));
        e("trailing_zeros", res(|| IntExt::trailing_zeros(a)), res(|| a.trailing_zeros()));
        let p = (b as u32) % 70;
        e("pow", res(|| IntExt::pow(a, p)), res(|| a.pow(p)));
        $n += 1;
    }};
}

macro_rules! signed {
    ($t:ty, $a:expr) => {{
        let a: $t = $a;
        assert_eq!(res(|| SignedExt::abs(a)), res(|| a.abs()), "{}::abs({})", stringify!($t), a);
        assert_eq!(SignedExt::signum(a), a.signum());
        assert_eq!(SignedExt::is_positive(a), a.is_positive());
        assert_eq!(SignedExt::is_negative(a), a.is_negative());
    }};
}

macro_rules! unsigned {
    ($t:ty, $a:expr) => {{
        let a: $t = $a;
        assert_eq!(UnsignedExt::is_power_of_two(a), a.is_power_of_two(), "{}::is_power_of_two({})", stringify!($t), a);
    }};
}

/// Edge values of a type: 0, ±1, MIN, MAX, near them, powers of two.
macro_rules! edges {
    ($t:ty) => {{
        let mut v: Vec<$t> = vec![0, 1, <$t>::MAX, <$t>::MIN, <$t>::MAX - 1, <$t>::MIN + 1, 2, 3, 7, 10];
        for k in 0..<$t>::BITS {
            let p = (1 as $t).wrapping_shl(k);
            v.push(p);
            v.push(p.wrapping_sub(1));
            v.push(p.wrapping_add(1));
            v.push(p.wrapping_neg());
        }
        v
    }};
}

macro_rules! wide {
    ($t:ty, $r:expr, $n:expr, $kind:ident) => {{
        let e = edges!($t);
        for &a in &e {
            for &b in &e {
                pair!($t, a, b, $n);
            }
            $kind!($t, a);
        }
        for _ in 0..4000 {
            let (a, b) = ($r.next() as $t, ($r.next() >> ($r.next() % 64)) as $t);
            pair!($t, a, b, $n);
            $kind!($t, a);
        }
    }};
}

fn bits64(x: f64) -> u64 {
    x.to_bits()
}

fn same64(a: f64, b: f64) -> bool {
    a.is_nan() && b.is_nan() || a.to_bits() == b.to_bits()
}

fn same32(a: f32, b: f32) -> bool {
    a.is_nan() && b.is_nan() || a.to_bits() == b.to_bits()
}

fn main() {
    std::panic::set_hook(Box::new(|_| {}));
    let mut n = 0;
    // every pair of 8-bit values
    for a in i8::MIN..=i8::MAX {
        for b in i8::MIN..=i8::MAX {
            pair!(i8, a, b, n);
        }
        signed!(i8, a);
    }
    for a in 0..=u8::MAX {
        for b in 0..=u8::MAX {
            pair!(u8, a, b, n);
        }
        unsigned!(u8, a);
    }
    let mut r = Rng(1);
    wide!(i16, r, n, signed);
    wide!(u16, r, n, unsigned);
    wide!(i32, r, n, signed);
    wide!(u32, r, n, unsigned);
    wide!(i64, r, n, signed);
    wide!(u64, r, n, unsigned);
    wide!(isize, r, n, signed);
    wide!(usize, r, n, unsigned);

    // floats: specials, then random bits
    let mut fs: Vec<f64> = vec![0.0, -0.0, 0.5, -0.5, 1.5, -1.5, 2.5, -2.5, 0.49999999999999994, 1e300, -1e-300, f64::MAX, f64::MIN, f64::MIN_POSITIVE, 5e-324, f64::INFINITY, f64::NEG_INFINITY, f64::NAN, -f64::NAN, 4503599627370495.5, 4503599627370497.0, 9007199254740993.0, 0.99999999999999989, 3.0, -7.25];
    for _ in 0..20000 {
        let b = r.next();
        fs.push(f64::from_bits(b));
        fs.push((b % 20000) as f64 / 64.0 - 150.0);
    }
    for (i, &a) in fs.iter().enumerate() {
        let b = fs[(i * 7 + 3) % fs.len()];
        let chk = |m: &str, x: f64, y: f64| assert!(same64(x, y), "f64::{}({:?} {:x}, {:?}) = {:?}, want {:?}", m, a, bits64(a), b, x, y);
        chk("abs", FloatExt::abs(a), a.abs());
        chk("floor", FloatExt::floor(a), a.floor());
        chk("ceil", FloatExt::ceil(a), a.ceil());
        chk("round", FloatExt::round(a), a.round());
        chk("trunc", FloatExt::trunc(a), a.trunc());
        chk("signum", FloatExt::signum(a), a.signum());
        chk("min", FloatExt::min(a, b), a.min(b));
        chk("max", FloatExt::max(a, b), a.max(b));
        assert_eq!(FloatExt::is_nan(a), a.is_nan());
        let p = (i % 41) as i32 - 20;
        if a.is_finite() && a.abs() < 1e4 {
            chk("powi", FloatExt::powi(a, p), a.powi(p));
        }
        let (a32, b32) = (a as f32, b as f32);
        let chk32 = |m: &str, x: f32, y: f32| assert!(same32(x, y), "f32::{}({:?}, {:?}) = {:?}, want {:?}", m, a32, b32, x, y);
        chk32("abs", FloatExt::abs(a32), a32.abs());
        chk32("floor", FloatExt::floor(a32), a32.floor());
        chk32("ceil", FloatExt::ceil(a32), a32.ceil());
        chk32("round", FloatExt::round(a32), a32.round());
        chk32("trunc", FloatExt::trunc(a32), a32.trunc());
        chk32("signum", FloatExt::signum(a32), a32.signum());
        chk32("min", FloatExt::min(a32, b32), a32.min(b32));
        chk32("max", FloatExt::max(a32, b32), a32.max(b32));
        if a32.is_finite() && a32.abs() < 100.0 {
            chk32("powi", FloatExt::powi(a32, p / 2), a32.powi(p / 2));
        }
        n += 1;
    }
    let b = f32::from_bits(0x3f7f_ffff);
    assert!(same32(FloatExt::round(b), b.round()));

    // every char
    for u in 0..=0x10FFFFu32 {
        let c = match char::from_u32(u) {
            Some(c) => c,
            None => continue,
        };
        let s = [
            CharExt::is_alphabetic(c), CharExt::is_numeric(c), CharExt::is_alphanumeric(c), CharExt::is_whitespace(c),
            CharExt::is_uppercase(c), CharExt::is_lowercase(c), CharExt::is_ascii(&c), CharExt::is_ascii_alphabetic(&c),
            CharExt::is_ascii_uppercase(&c), CharExt::is_ascii_lowercase(&c), CharExt::is_ascii_alphanumeric(&c),
            CharExt::is_ascii_digit(&c), CharExt::is_ascii_hexdigit(&c), CharExt::is_ascii_punctuation(&c),
            CharExt::is_ascii_graphic(&c), CharExt::is_ascii_whitespace(&c), CharExt::is_ascii_control(&c),
        ];
        let t = [
            c.is_alphabetic(), c.is_numeric(), c.is_alphanumeric(), c.is_whitespace(), c.is_uppercase(), c.is_lowercase(),
            c.is_ascii(), c.is_ascii_alphabetic(), c.is_ascii_uppercase(), c.is_ascii_lowercase(), c.is_ascii_alphanumeric(),
            c.is_ascii_digit(), c.is_ascii_hexdigit(), c.is_ascii_punctuation(), c.is_ascii_graphic(), c.is_ascii_whitespace(),
            c.is_ascii_control(),
        ];
        assert_eq!(s, t, "{:?}", c);
        assert_eq!(CharExt::to_ascii_uppercase(&c), c.to_ascii_uppercase());
        assert_eq!(CharExt::to_ascii_lowercase(&c), c.to_ascii_lowercase());
        assert_eq!(CharExt::len_utf8(c), c.len_utf8());
        if u < 0x300 {
            for radix in 0..40 {
                assert_eq!(res(|| o(CharExt::to_digit(c, radix))), res(|| c.to_digit(radix)), "{:?}.to_digit({})", c, radix);
                assert_eq!(res(|| CharExt::is_digit(c, radix)), res(|| c.is_digit(radix)));
            }
        }
        n += 1;
    }
    for num in 0..40 {
        for radix in 0..40 {
            assert_eq!(res(|| o(<char as CharExt>::from_digit(num, radix))), res(|| char::from_digit(num, radix)), "from_digit({}, {})", num, radix);
        }
    }
    println!("num_check: {} cases", n);
}
