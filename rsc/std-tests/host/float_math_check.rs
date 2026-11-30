// Host-only: G84's float methods (std/num.rs's FloatExt: the libm calls,
// core's formulas and bit-level methods) against core's and std's, by
// path, for f64 and f32: specials, then random bits and moderate values.
// NaN results match as NaN; clamp's panic message as core's. Built and
// run by ../run.sh.
use stdlite::num::FloatExt;

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        self.0 ^ (self.0 >> 29)
    }
}

fn same64(a: f64, b: f64) -> bool {
    a.is_nan() && b.is_nan() || a.to_bits() == b.to_bits()
}

fn same32(a: f32, b: f32) -> bool {
    a.is_nan() && b.is_nan() || a.to_bits() == b.to_bits()
}

fn panic_msg<R>(f: impl FnOnce() -> R + std::panic::UnwindSafe) -> Option<String> {
    match std::panic::catch_unwind(f) {
        Ok(_) => None,
        Err(e) => Some(match e.downcast::<String>() {
            Ok(s) => *s,
            Err(e) => e.downcast::<&str>().map(|s| s.to_string()).unwrap_or_default(),
        }),
    }
}

fn main() {
    std::panic::set_hook(Box::new(|_| {}));
    let mut n = 0;
    let mut r = Rng(7);
    let mut fs: Vec<f64> = vec![
        0.0, -0.0, 0.5, -0.5, 1.0, -1.0, 1.5, -1.5, 2.0, 2.5, -2.5, 0.99, -0.99, 3.0, -7.25, 10.0, 100.0, 1e-10, -1e-10, 1e300, -1e-300,
        f64::MAX, f64::MIN, f64::MIN_POSITIVE, 5e-324, f64::INFINITY, f64::NEG_INFINITY, f64::NAN, -f64::NAN, std::f64::consts::PI,
        -std::f64::consts::FRAC_PI_2, 1e16, 720.0, -360.0, 0.1,
    ];
    for _ in 0..4000 {
        let b = r.next();
        fs.push(f64::from_bits(b));
        fs.push((b % 200000) as f64 / 1000.0 - 100.0);
        fs.push((b % 2001) as f64 / 1000.0 - 1.0);
    }
    for (i, &a) in fs.iter().enumerate() {
        let b = fs[(i * 7 + 3) % fs.len()];
        let c = fs[(i * 13 + 5) % fs.len()];
        let chk = |m: &str, x: f64, y: f64| assert!(same64(x, y), "f64::{}({:?}, {:?}, {:?}) = {:?}, want {:?}", m, a, b, c, x, y);
        chk("sqrt", FloatExt::sqrt(a), a.sqrt());
        chk("cbrt", FloatExt::cbrt(a), a.cbrt());
        chk("powf", FloatExt::powf(a, b), a.powf(b));
        chk("exp", FloatExt::exp(a), a.exp());
        chk("exp2", FloatExt::exp2(a), a.exp2());
        chk("exp_m1", FloatExt::exp_m1(a), a.exp_m1());
        chk("ln", FloatExt::ln(a), a.ln());
        chk("ln_1p", FloatExt::ln_1p(a), a.ln_1p());
        chk("log", FloatExt::log(a, b), a.log(b));
        chk("log2", FloatExt::log2(a), a.log2());
        chk("log10", FloatExt::log10(a), a.log10());
        chk("sin", FloatExt::sin(a), a.sin());
        chk("cos", FloatExt::cos(a), a.cos());
        chk("tan", FloatExt::tan(a), a.tan());
        chk("asin", FloatExt::asin(a), a.asin());
        chk("acos", FloatExt::acos(a), a.acos());
        chk("atan", FloatExt::atan(a), a.atan());
        chk("atan2", FloatExt::atan2(a, b), a.atan2(b));
        chk("sinh", FloatExt::sinh(a), a.sinh());
        chk("cosh", FloatExt::cosh(a), a.cosh());
        chk("tanh", FloatExt::tanh(a), a.tanh());
        chk("asinh", FloatExt::asinh(a), a.asinh());
        chk("acosh", FloatExt::acosh(a), a.acosh());
        chk("atanh", FloatExt::atanh(a), a.atanh());
        chk("hypot", FloatExt::hypot(a, b), a.hypot(b));
        chk("mul_add", FloatExt::mul_add(a, b, c), a.mul_add(b, c));
        chk("fract", FloatExt::fract(a), a.fract());
        chk("recip", FloatExt::recip(a), a.recip());
        chk("to_degrees", FloatExt::to_degrees(a), a.to_degrees());
        chk("to_radians", FloatExt::to_radians(a), a.to_radians());
        chk("div_euclid", FloatExt::div_euclid(a, b), a.div_euclid(b));
        chk("rem_euclid", FloatExt::rem_euclid(a, b), a.rem_euclid(b));
        chk("copysign", FloatExt::copysign(a, b), a.copysign(b));
        let (s1, c1) = FloatExt::sin_cos(a);
        let (s2, c2) = a.sin_cos();
        chk("sin_cos.0", s1, s2);
        chk("sin_cos.1", c1, c2);
        assert_eq!(FloatExt::total_cmp(&a, &b), a.total_cmp(&b), "total_cmp {:?} {:?}", a, b);
        assert_eq!(
            (FloatExt::is_finite(a), FloatExt::is_infinite(a), FloatExt::is_sign_positive(a), FloatExt::is_sign_negative(a)),
            (a.is_finite(), a.is_infinite(), a.is_sign_positive(), a.is_sign_negative()),
            "{:?}",
            a
        );
        let (lo, hi) = (b, c);
        let x = panic_msg(move || FloatExt::clamp(a, lo, hi));
        let y = panic_msg(move || a.clamp(lo, hi));
        assert_eq!(x, y, "clamp {:?} {:?} {:?}", a, lo, hi);
        if x.is_none() {
            chk("clamp", FloatExt::clamp(a, lo, hi), a.clamp(lo, hi));
        }

        let (a, b, c) = (a as f32, b as f32, c as f32);
        let chk = |m: &str, x: f32, y: f32| assert!(same32(x, y), "f32::{}({:?}, {:?}, {:?}) = {:?}, want {:?}", m, a, b, c, x, y);
        chk("sqrt", FloatExt::sqrt(a), a.sqrt());
        chk("cbrt", FloatExt::cbrt(a), a.cbrt());
        chk("powf", FloatExt::powf(a, b), a.powf(b));
        chk("exp", FloatExt::exp(a), a.exp());
        chk("exp2", FloatExt::exp2(a), a.exp2());
        chk("exp_m1", FloatExt::exp_m1(a), a.exp_m1());
        chk("ln", FloatExt::ln(a), a.ln());
        chk("ln_1p", FloatExt::ln_1p(a), a.ln_1p());
        chk("log", FloatExt::log(a, b), a.log(b));
        chk("log2", FloatExt::log2(a), a.log2());
        chk("log10", FloatExt::log10(a), a.log10());
        chk("sin", FloatExt::sin(a), a.sin());
        chk("cos", FloatExt::cos(a), a.cos());
        chk("tan", FloatExt::tan(a), a.tan());
        chk("asin", FloatExt::asin(a), a.asin());
        chk("acos", FloatExt::acos(a), a.acos());
        chk("atan", FloatExt::atan(a), a.atan());
        chk("atan2", FloatExt::atan2(a, b), a.atan2(b));
        chk("sinh", FloatExt::sinh(a), a.sinh());
        chk("cosh", FloatExt::cosh(a), a.cosh());
        chk("tanh", FloatExt::tanh(a), a.tanh());
        chk("asinh", FloatExt::asinh(a), a.asinh());
        chk("acosh", FloatExt::acosh(a), a.acosh());
        chk("atanh", FloatExt::atanh(a), a.atanh());
        chk("hypot", FloatExt::hypot(a, b), a.hypot(b));
        chk("mul_add", FloatExt::mul_add(a, b, c), a.mul_add(b, c));
        chk("fract", FloatExt::fract(a), a.fract());
        chk("recip", FloatExt::recip(a), a.recip());
        chk("to_degrees", FloatExt::to_degrees(a), a.to_degrees());
        chk("to_radians", FloatExt::to_radians(a), a.to_radians());
        chk("div_euclid", FloatExt::div_euclid(a, b), a.div_euclid(b));
        chk("rem_euclid", FloatExt::rem_euclid(a, b), a.rem_euclid(b));
        chk("copysign", FloatExt::copysign(a, b), a.copysign(b));
        assert_eq!(FloatExt::total_cmp(&a, &b), a.total_cmp(&b), "total_cmp {:?} {:?}", a, b);
        assert_eq!(
            (FloatExt::is_finite(a), FloatExt::is_infinite(a), FloatExt::is_sign_positive(a), FloatExt::is_sign_negative(a)),
            (a.is_finite(), a.is_infinite(), a.is_sign_positive(), a.is_sign_negative()),
            "{:?}",
            a
        );
        let (lo, hi) = (b, c);
        let x = panic_msg(move || FloatExt::clamp(a, lo, hi));
        let y = panic_msg(move || a.clamp(lo, hi));
        assert_eq!(x, y, "clamp {:?} {:?} {:?}", a, lo, hi);
        if x.is_none() {
            chk("clamp", FloatExt::clamp(a, lo, hi), a.clamp(lo, hi));
        }
        n += 2;
    }
    println!("float_math_check: {} cases", n);
}
