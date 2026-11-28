//@ milestone: M2
fn churn(n: u32) -> u64 {
    let mut a: u64 = 1;
    let mut b: u64 = 2;
    let mut c: u64 = 3;
    let mut d: u64 = 4;
    let mut e: i64 = -5;
    let mut f: i64 = 6;
    let mut g: u64 = 7;
    let mut h: i64 = -8;
    for i in 0..n as u64 {
        a = (a + b + i) % 0xfff_ffff_ffff;
        b = (b ^ (c << 3)) % 0xffff_ffff_fff1;
        c = (c + d * 31) % 0x1_0000_0000_000f;
        d = (d >> 1) + a % 1000;
        e = (e * 3 - f) % 1_000_000_000_007;
        f = (f + h) % 99_999_999_977;
        g = (g * 5 + 1) % 0x7fff_ffff_ffff;
        h = (h - e / 7) % 12_345_678_910;
    }
    a ^ b ^ c ^ d ^ e as u64 ^ f as u64 ^ g ^ h as u64
}

fn main() {
    println!("{}", churn(1));
    println!("{}", churn(100));
    println!("{}", churn(5000));
}
