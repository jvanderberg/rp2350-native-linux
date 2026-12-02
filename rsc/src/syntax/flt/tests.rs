//! `flt::parse` against core's `f64::from_str` and `f32::from_str`, bit
//! for bit. `RSC_FLT_N` sets the number of random strings (default one
//! million in a release build, 100,000 in a debug one).

extern crate std;

use std::format;
use std::string::String;
use std::vec::Vec;

use super::parse;

/// Both widths agree with core on `s`.
fn check(s: &str) {
    let w64 = s.parse::<f64>().unwrap_or_else(|_| panic!("core rejects {:?}", s)).to_bits();
    let w32 = s.parse::<f32>().unwrap().to_bits() as u64;
    let g64 = parse(s.as_bytes(), false);
    let g32 = parse(s.as_bytes(), true);
    if g64 != Some(w64) || g32 != Some(w32) {
        panic!("{:?}: f64 {:x?} want {:x}, f32 {:x?} want {:x}", s, g64, w64, g32, w32);
    }
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
    fn digits(&mut self, out: &mut String, n: u64) {
        // runs of 0s and 9s now and then (carries, trailing zeros)
        let bias = self.below(4);
        for _ in 0..n {
            let d = match (bias, self.below(3)) {
                (0, 0) => 0,
                (1, 0) => 9,
                _ => self.below(10),
            };
            out.push((b'0' + d as u8) as char);
        }
    }
}

/// A random literal: integer digits, a fraction, an exponent.
fn random(r: &mut Rng) -> String {
    let mut s = String::new();
    let long = r.below(16) == 0;
    let (ni, nf) = if long { (r.below(400), r.below(500)) } else { (r.below(21), r.below(21)) };
    let ni = if ni + nf == 0 { 1 } else { ni };
    if r.below(8) == 0 {
        for _ in 0..r.below(5) {
            s.push('0');
        }
    }
    r.digits(&mut s, ni);
    if nf > 0 || r.below(4) == 0 {
        s.push('.');
        if r.below(6) == 0 {
            for _ in 0..r.below(30) {
                s.push('0');
            }
        }
        r.digits(&mut s, nf);
    }
    if r.below(3) != 0 {
        s.push(if r.below(2) == 0 { 'e' } else { 'E' });
        let e = match r.below(20) {
            0 => r.below(100_000) as i64,
            1 => r.below(30) as i64 + 300,
            2 => r.below(30) as i64 + 320,
            3 => r.below(60) as i64 + 30,
            _ => r.below(360) as i64,
        };
        let neg = r.below(2) == 0;
        if neg {
            s.push('-');
        } else if r.below(4) == 0 {
            s.push('+');
        }
        s.push_str(&format!("{}", e));
    }
    s
}

/// The exact decimal value of a finite non-negative f64: (digits, e) with
/// value digits * 10^e.
fn exact(x: f64) -> (Vec<u8>, i64) {
    let s = format!("{:.800e}", x);
    let (m, e) = s.split_once('e').unwrap();
    let ds: Vec<u8> = m.bytes().filter(|c| c.is_ascii_digit()).map(|c| c - b'0').collect();
    let e: i64 = e.parse().unwrap();
    let n = ds.len() as i64 - 1;
    (ds, e - n)
}

/// (a + b) / 2 exactly, as a literal; and just above and just below it.
fn midpoints(a: f64, b: f64) -> [String; 3] {
    let (mut x, ex) = exact(a);
    let (mut y, ey) = exact(b);
    let e = ex.min(ey);
    x.extend(core::iter::repeat(0).take((ex - e) as usize));
    y.extend(core::iter::repeat(0).take((ey - e) as usize));
    let n = x.len().max(y.len()) + 1;
    let pad = |v: &mut Vec<u8>| {
        let k = n - v.len();
        v.splice(0..0, core::iter::repeat(0).take(k));
    };
    pad(&mut x);
    pad(&mut y);
    // sum * 10 / 2, digit by digit
    let mut sum = std::vec![0u8; n + 1];
    let mut c = 0;
    for i in (0..n).rev() {
        let t = x[i] + y[i] + c;
        sum[i] = t % 10;
        c = t / 10;
    }
    let mut half = Vec::with_capacity(n + 1);
    let mut rem = 0u32;
    for &d in &sum {
        let t = rem * 10 + d as u32;
        half.push((t / 2) as u8);
        rem = t % 2;
    }
    assert_eq!(rem, 0);
    let e = e - 1;
    let text = |v: &[u8]| -> String {
        let s: String = v.iter().map(|&d| (b'0' + d) as char).collect();
        let s = s.trim_start_matches('0');
        if s.is_empty() { String::from("0") } else { String::from(s) }
    };
    let mid = text(&half);
    let above = format!("{}0000001e{}", mid, e - 7);
    // below: minus one in the last place, then 9s
    let mut lo = half.clone();
    let mut i = lo.len() - 1;
    loop {
        if lo[i] > 0 {
            lo[i] -= 1;
            break;
        }
        lo[i] = 9;
        i -= 1;
    }
    let below = format!("{}999e{}", text(&lo), e - 3);
    [format!("{}e{}", mid, e), above, below]
}

#[test]
fn random_literals() {
    // a million in a release build (`cargo test --release flt`, about 10 s)
    let dflt = if cfg!(debug_assertions) { 100_000 } else { 1_000_000 };
    let n: u64 = std::env::var("RSC_FLT_N").ok().and_then(|v| v.parse().ok()).unwrap_or(dflt);
    let mut r = Rng(0x2545_f491_4f6c_dd1d);
    for _ in 0..n {
        check(&random(&mut r));
    }
}

/// The shortest strings that round-trip (core's `{}` and `{:e}`), of
/// random f64 and f32 bit patterns.
#[test]
fn shortest_round_trip() {
    let mut r = Rng(0x9e37_79b9_7f4a_7c15);
    for _ in 0..100_000 {
        let x = f64::from_bits(r.next() & !(1 << 63));
        if x.is_finite() {
            check(&format!("{}", x));
            check(&format!("{:e}", x));
        }
        let y = f32::from_bits(r.next() as u32 & !(1 << 31));
        if y.is_finite() {
            let s = format!("{:e}", y);
            assert_eq!(parse(s.as_bytes(), true), Some(y.to_bits() as u64), "{}", s);
            check(&s);
            check(&format!("{}", y));
        }
    }
}

/// Exactly halfway between two neighbours (ties to even), and a hair
/// either side, for f64 and f32, normal and subnormal.
#[test]
fn halfway() {
    let mut r = Rng(0xd1b5_4a32_d192_ed03);
    for k in 0..6_000 {
        let bits = match k % 4 {
            0 => r.below(1 << 52),                         // subnormal
            1 => r.next() & ((1 << 63) - 1),               // anywhere
            2 => (r.below(80) + 1023 - 40) << 52 | r.below(1 << 52), // near 1
            _ => r.below(64) | (r.below(2047) << 52),      // few mantissa bits
        };
        let a = f64::from_bits(bits);
        let b = f64::from_bits(bits + 1);
        if !b.is_finite() {
            continue;
        }
        for s in midpoints(a, b) {
            check(&s);
        }
        let bits = match k % 3 {
            0 => r.below(1 << 23) as u32,
            _ => r.below(0x7f7f_ffff) as u32,
        };
        let (a, b) = (f32::from_bits(bits), f32::from_bits(bits + 1));
        for s in midpoints(a as f64, b as f64) {
            check(&s);
        }
    }
}

#[test]
fn hard_cases() {
    for s in [
        "0", "0.0", "000", "0e0", "0e999999999999999", "0.000e-99999", "1", "1.", ".5", "1e0", "1E+0",
        "0.1", "0.2", "0.3", "1e23", "8.98846567431158e307", "9007199254740993", "9007199254740992.5",
        "2.2250738585072011e-308", "2.2250738585072012e-308", "2.2250738585072014e-308",
        "4.9406564584124654e-324", "2.4703282292062327e-324", "2.4703282292062328e-324",
        "2.47032822920623272088e-324", "4.94065645841246544176568792868e-324",
        "1.7976931348623157e308", "1.7976931348623158e308", "1.7976931348623159e308", "1e308", "1e309",
        "179769313486231580793728971405303415079934132710037826936173778980444968292764750946649017977587207096330286416692887910946555547851940402630657488671505820681908902000708383676273854845817711531764475730270069855571366959622842914819860834936475292719074168444365510704342711559699508093042880177904174497792",
        "179769313486231580793728971405303415079934132710037826936173778980444968292764750946649017977587207096330286416692887910946555547851940402630657488671505820681908902000708383676273854845817711531764475730270069855571366959622842914819860834936475292719074168444365510704342711559699508093042880177904174497791",
        "1e-400", "1e400", "1e-99999999999999999999", "1e99999999999999999999",
        "1.00000005960464477550", "1.0000000596046447755", "7.038531e-26", "3.4028235e38", "3.4028236e38",
        "3.40282356779733661637539395458142568448e38", "3.40282356779733661637539395458142568447e38",
        "1.17549435e-38", "1.4e-45", "7.0e-46", "7.006492321624085e-46", "7.006492321624086e-46",
        "16777217", "16777216.5", "33554435", "123456789012345678901234567890", "1.2345678901234567890123456789e-200",
        "0.000000000000000000000000000000000000000000000000000000000000000000000000000000001",
        "100000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
    ] {
        check(s);
    }
    // a halfway point carried far past CAP digits, nonzero only at the end
    let mut s = String::from("9007199254740993");
    s.push('.');
    for _ in 0..1000 {
        s.push('0');
    }
    check(&s);
    s.push('1');
    check(&s);
}

#[test]
fn not_floats() {
    for s in ["", ".", "e5", "1e", "1e+", "1e-", "1x", "1.2.3", "1e5.0", "-1", "+1", "inf", "1_0"] {
        assert_eq!(parse(s.as_bytes(), false), None, "{:?}", s);
    }
}
