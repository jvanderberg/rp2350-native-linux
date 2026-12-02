//@ milestone: M2
fn mix(n: i32) -> i32 {
    let mut a = 1;
    let mut b = 2;
    let mut c = 3;
    let mut d = 4;
    let mut e = 5;
    let mut f = 6;
    let mut g = 7;
    let mut h = 8;
    let mut i = 9;
    let mut j = 10;
    let mut k = 11;
    let mut l = 12;
    let mut m = 13;
    let mut o = 14;
    for t in 0..n {
        a = (a + b * 3 + t) % 10007;
        b = (b + c * 5) % 10009;
        c = (c ^ d) + 1;
        d = (d + e) % 997;
        e = (e * 7 + f) % 10037;
        f = (f + g + h) % 10039;
        g = (g * 3 + i) % 10061;
        h = (h + a) % 10067;
        i = (i ^ j) % 10069 + 1;
        j = (j + k * 2) % 10079;
        k = (k + l) % 10091;
        l = (l * 5 + m) % 10093;
        m = (m + o + a) % 10099;
        o = (o + b + c) % 10103;
    }
    a + b + c + d + e + f + g + h + i + j + k + l + m + o
}

fn live_across(n: u32) -> u64 {
    let x0: u64 = n as u64;
    let x1 = x0 * 3 + 1;
    let x2 = x1 * 3 + 1;
    let x3 = x2 * 3 + 1;
    let x4 = x3 * 3 + 1;
    let x5 = x4 * 3 + 1;
    let x6 = x5 * 3 + 1;
    let x7 = x6 * 3 + 1;
    let x8 = x7 * 3 + 1;
    let x9 = x8 * 3 + 1;
    let mut s: u64 = 0;
    for r in 0..n as u64 {
        s += x0 ^ r;
        s += x1 & r;
        s += x2 | r;
        s += x3 % (r + 1);
        s += x4 / (r + 1);
        s += x5 >> (r % 8);
        s += x6 & 0xff;
        s += x7 % 1000;
        s += x8 % 77;
        s += x9 % 3;
        s %= 1_000_000_000_000;
    }
    s + x9
}

fn nested(n: i32) -> i64 {
    let mut total: i64 = 0;
    let mut p = 1i64;
    let mut q = 2i64;
    let mut r = 3i64;
    for i in 0..n {
        let mut row: i64 = 0;
        for j in 0..n {
            let mut cell = i as i64 * j as i64;
            for k in 0..3 {
                cell = (cell * p + q - r * k as i64) % 65521;
            }
            row += cell;
            p = (p + 1) % 17 + 1;
        }
        q = (q * 3 + row) % 9973;
        r = (r + q) % 31;
        total += row;
    }
    total + p + q + r
}

fn main() {
    println!("{}", mix(10));
    println!("{}", mix(1000));
    println!("{}", live_across(50));
    println!("{}", nested(12));
}
