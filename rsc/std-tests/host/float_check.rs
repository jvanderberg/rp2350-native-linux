// Host-only: G50's FromStr for f64 and f32 against core's, by path: the
// grammar's edges, halfway and subnormal boundaries, overflow, long
// mantissas, round trips of random bit patterns, and random decimal
// strings. The bits must match exactly (NaN's too), and an error's
// Display and Debug. Built and run by ../run.sh.

use stdlite::result::Result as SResult;
use stdlite::str::FromStr as SFromStr;

fn check(s: &str, n: &mut u64) {
    let a = match <f64 as SFromStr>::from_str(s) {
        SResult::Ok(x) => Ok(x.to_bits()),
        SResult::Err(e) => Err((format!("{}", e), format!("{:?}", e))),
    };
    let b = match s.parse::<f64>() {
        Ok(x) => Ok(x.to_bits()),
        Err(e) => Err((format!("{}", e), format!("{:?}", e))),
    };
    assert_eq!(a, b, "f64 {:?}", s);
    let a = match <f32 as SFromStr>::from_str(s) {
        SResult::Ok(x) => Ok(x.to_bits()),
        SResult::Err(e) => Err(format!("{}", e)),
    };
    let b = match s.parse::<f32>() {
        Ok(x) => Ok(x.to_bits()),
        Err(e) => Err(format!("{}", e)),
    };
    assert_eq!(a, b, "f32 {:?}", s);
    *n += 1;
}

fn main() {
    let mut n = 0;
    let fixed = [
        "", "+", "-", ".", "e", "e1", "1e", "1e+", "1e-", "1.", ".5", "-.5", "+.5e1", "1_0", " 1", "1 ", "0x10", "1.2.3", "1e1.5",
        "--1", "+-1", "nan", "NaN", "-nan", "+NAN", "nan1", "inf", "-inf", "+Inf", "infinity", "-InFiNiTy", "infin", "infinityy",
        "0", "-0", "+0.0", "0e999999", "1e999999", "-1e999999", "1e-999999", "00000.000000e-5", "0.0000000001", "1e0", "1E5",
        "123456789012345678901234567890", "9007199254740992", "9007199254740993", "9007199254740994", "9007199254740995",
        "2.2250738585072011e-308", "2.2250738585072014e-308", "2.2250738585072012e-308", "4.9e-324", "5e-324",
        "2.4703282292062327e-324", "2.4703282292062328e-324", "2.4703282292062327208828439643411068618252990130716238221279284125033775364e-324",
        "1.7976931348623157e308", "1.7976931348623158e308", "1.7976931348623159e308", "1.797693134862315807e308", "1e308", "1e309",
        "3.4028234663852886e38", "3.4028235677973366e38", "3.4028236e38", "1.17549435e-38", "1.4e-45", "7e-46", "7.1e-46",
        "0.1", "0.2", "0.3", "3.14159", "2.718281828459045", "1e23", "8.589973e9", "1.00000005960464477539062499",
        "1.000000059604644775390625", "1.00000005960464477539062501", "16777217", "33554435", "123.456e-7", "6.02214076e23",
    ];
    for s in fixed {
        check(s, &mut n);
    }
    // a long mantissa (over 768 digits), near a halfway point
    let mut long = String::from("1.");
    for _ in 0..800 {
        long.push('0');
    }
    long.push('1');
    check(&long, &mut n);
    let mut half = String::from("9007199254740993");
    for _ in 0..780 {
        half.push('0');
    }
    check(&half, &mut n);
    half.push('1');
    check(&half, &mut n);
    let mut r: u64 = 0x1234_5678_9abc_def1;
    let mut next = || {
        r = r.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        r
    };
    // round trips of random bits, as {} and {:e}, and f32's
    for _ in 0..40_000 {
        let x = f64::from_bits(next());
        if x.is_finite() {
            check(&format!("{}", x), &mut n);
            check(&format!("{:e}", x), &mut n);
        }
        let y = f32::from_bits(next() as u32);
        if y.is_finite() {
            check(&format!("{}", y), &mut n);
            check(&format!("{:e}", y), &mut n);
        }
    }
    // random decimal strings: 1 to 25 digits, a dot somewhere, an exponent
    for _ in 0..60_000 {
        let v = next();
        let nd = 1 + (v % 25) as usize;
        let mut s = String::new();
        if v & (1 << 40) != 0 {
            s.push('-');
        }
        let dot = ((v >> 8) % (nd as u64 + 2)) as usize;
        let mut w = next();
        for k in 0..nd {
            if k == dot {
                s.push('.');
            }
            s.push((b'0' + (w % 10) as u8) as char);
            w /= 10;
            if w == 0 {
                w = next();
            }
        }
        if (v >> 20) % 3 != 0 {
            let e = ((v >> 24) % 700) as i64 - 350;
            s.push_str(&format!("e{}", e));
        }
        check(&s, &mut n);
    }
    println!("float_check: {} cases", n);
}
