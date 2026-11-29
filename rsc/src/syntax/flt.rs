//! Decimal to binary floating point, correctly rounded (to nearest, ties
//! to even), for float literals. A replacement for `str::parse::<f64>`
//! whose dec2flt brings about 14 KiB into the board's text (most of it a
//! 10 KiB table of powers of five); this is exact big-integer arithmetic,
//! slower but small, and a literal is parsed once.
//!
//! The value is `digits * 10^e`, as a ratio N / D of big integers. Scale
//! it by a power of two so that the quotient has p + 2 bits, divide (bit
//! by bit: the quotient is short), and round on the guard bit and the
//! remainder. Agreement with core's parser is tested bit for bit (see the
//! tests).

use alloc::vec;
use alloc::vec::Vec;

/// At most this many significant digits are kept; past it only whether
/// any digit is nonzero matters (a halfway point between two f64s has at
/// most 767 significant digits).
const CAP: usize = 800;

/// Little-endian 32-bit limbs.
type Big = Vec<u32>;

fn mul_add(a: &mut Big, m: u32, mut c: u32) {
    for x in a.iter_mut() {
        let t = *x as u64 * m as u64 + c as u64;
        *x = t as u32;
        c = (t >> 32) as u32;
    }
    if c != 0 {
        a.push(c);
    }
}

fn bits(a: &Big) -> u32 {
    let mut n = a.len();
    while n > 0 && a[n - 1] == 0 {
        n -= 1;
    }
    if n == 0 {
        return 0;
    }
    32 * n as u32 - a[n - 1].leading_zeros()
}

fn shl(a: &mut Big, n: u32) {
    let (w, b) = ((n / 32) as usize, n % 32);
    if b != 0 {
        let mut c = 0;
        for x in a.iter_mut() {
            let t = *x;
            *x = (t << b) | c;
            c = t >> (32 - b);
        }
        a.push(c);
    }
    a.splice(0..0, core::iter::repeat(0).take(w));
}

fn shr1(a: &mut Big) {
    let mut c = 0;
    for x in a.iter_mut().rev() {
        let t = *x;
        *x = (t >> 1) | c;
        c = t << 31;
    }
}

/// a >= b
fn ge(a: &Big, b: &Big) -> bool {
    let n = a.len().max(b.len());
    for i in (0..n).rev() {
        let (x, y) = (a.get(i).copied().unwrap_or(0), b.get(i).copied().unwrap_or(0));
        if x != y {
            return x > y;
        }
    }
    true
}

/// a -= b (a >= b)
fn sub(a: &mut Big, b: &Big) {
    let mut borrow = 0u64;
    for i in 0..a.len() {
        let t = (a[i] as u64).wrapping_sub(b.get(i).copied().unwrap_or(0) as u64 + borrow);
        a[i] = t as u32;
        borrow = (t >> 63) & 1;
    }
}

fn pow10(a: &mut Big, mut k: u32) {
    while k > 0 {
        let s = k.min(9);
        mul_add(a, 10u32.pow(s), 0);
        k -= s;
    }
}

/// The bits of the float nearest the decimal `s`: `digits[.digits][e[+-]digits]`
/// (no sign, no `_`), as an f32's (`single`) or an f64's. None if `s` is
/// not of that form.
#[inline(never)]
pub fn parse(s: &[u8], single: bool) -> Option<u64> {
    // the significant digits, the power of ten of the last one kept, and
    // whether a digit past CAP was nonzero
    let mut ds: Vec<u8> = Vec::new();
    let mut e10: i64 = 0;
    let mut tail = false;
    let mut any = false;
    let mut i = 0;
    let mut frac = false;
    while i < s.len() {
        let c = s[i];
        if c == b'.' && !frac {
            frac = true;
        } else if c.is_ascii_digit() {
            any = true;
            let d = c - b'0';
            if ds.len() < CAP && (d != 0 || !ds.is_empty()) {
                ds.push(d);
                e10 -= frac as i64;
            } else if ds.is_empty() {
                e10 -= frac as i64;
            } else {
                tail |= d != 0;
                e10 += !frac as i64;
            }
        } else {
            break;
        }
        i += 1;
    }
    if !any {
        return None;
    }
    if i < s.len() {
        if s[i] | 0x20 != b'e' {
            return None;
        }
        i += 1;
        let neg = s.get(i) == Some(&b'-');
        if matches!(s.get(i), Some(b'-' | b'+')) {
            i += 1;
        }
        if i == s.len() {
            return None;
        }
        let mut x: i64 = 0;
        for &c in &s[i..] {
            if !c.is_ascii_digit() {
                return None;
            }
            x = (x * 10 + (c - b'0') as i64).min(1 << 40);
        }
        e10 += if neg { -x } else { x };
    }
    let (p, emin, inf): (u32, i64, u64) = if single { (24, -149, 0xff << 23) } else { (53, -1074, 0x7ff << 52) };
    if ds.is_empty() {
        return Some(0);
    }
    if tail {
        ds.push(1);
        e10 -= 1;
    }
    let mag = ds.len() as i64 + e10;
    if mag > 310 {
        return Some(inf);
    }
    if mag < -330 {
        return Some(0);
    }
    let mut n: Big = vec![0];
    for &d in &ds {
        mul_add(&mut n, 10, d as u32);
    }
    let mut d: Big = vec![1];
    if e10 >= 0 {
        pow10(&mut n, e10 as u32);
    } else {
        pow10(&mut d, (-e10) as u32);
    }
    // n / d in (2^(bn-bd-1), 2^(bn-bd+1)): scaled by 2^sh into (2^p, 2^(p+2))
    let sh = (p + 1) as i64 - (bits(&n) as i64 - bits(&d) as i64);
    if sh > 0 {
        shl(&mut n, sh as u32);
    } else {
        shl(&mut d, (-sh) as u32);
    }
    shl(&mut d, p + 1);
    let mut q: u64 = 0;
    for k in (0..=p + 1).rev() {
        if ge(&n, &d) {
            sub(&mut n, &d);
            q |= 1 << k;
        }
        shr1(&mut d);
    }
    let mut sticky = n.iter().any(|&x| x != 0);
    // value = q * 2^g; make q p + 1 bits (the mantissa and a guard bit)
    let mut g = -sh;
    if q >> (p + 1) != 0 {
        sticky |= q & 1 != 0;
        q >>= 1;
        g += 1;
    }
    // the mantissa's unit is 2^(g + 1); below emin it is a subnormal's
    let mut e2 = g + 1;
    if e2 < emin {
        let k = (emin - e2).min(63) as u32;
        sticky |= q & ((1u64 << k) - 1) != 0;
        q >>= k;
        e2 = emin;
    }
    let mut m = q >> 1;
    if q & 1 != 0 && (sticky || m & 1 != 0) {
        m += 1;
    }
    if m >> p != 0 {
        m >>= 1;
        e2 += 1;
    }
    // a normal's exponent field counts from emin (a subnormal has e2 ==
    // emin and m below the hidden bit); past the top is infinity
    let b = m + (((e2 - emin) as u64) << (p - 1));
    Some(b.min(inf))
}

#[cfg(test)]
mod tests;
