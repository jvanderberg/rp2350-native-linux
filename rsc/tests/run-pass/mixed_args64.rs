//@ milestone: M2
fn a1(x: i32, y: u64) -> u64 {
    x as u64 + y
}

fn a2(x: i32, y: i32, z: i32, w: u64) -> u64 {
    (x + y + z) as u64 * w
}

fn a3(x: u64, y: i32, z: u64) -> u64 {
    x * 3 + y as u64 + z * 5
}

fn a4(x: i32, y: u64, z: i32, w: u64, v: i32) -> i64 {
    x as i64 - y as i64 + z as i64 * 100 - w as i64 + v as i64 * 10000
}

fn a5(p: u8, q: i64, r: u16, s: i64, t: u8, u: i64, v: bool) -> i64 {
    let s1 = p as i64 + q + r as i64 + s + t as i64 + u;
    if v { s1 } else { -s1 }
}

fn a6(x: f64, n: i32, y: f64, m: u64, z: f32) -> f64 {
    x * n as f64 + y * m as f64 + z as f64
}

fn a7(a: i32, b: (i32, u64), c: i32) -> u64 {
    a as u64 + b.0 as u64 * 10 + b.1 * 100 + c as u64 * 1000
}

fn a8(a: u64, b: u64, c: u64, d: u64, e: u64, f: u64) -> u64 {
    a ^ (b << 1) ^ (c << 2) ^ (d << 3) ^ (e << 4) ^ (f << 5)
}

fn chain(depth: u32, a: i32, b: u64, c: i32, d: u64, e: i64) -> i64 {
    if depth == 0 {
        return a as i64 + b as i64 + c as i64 + d as i64 + e;
    }
    chain(depth - 1, c, d + 1, a + 1, b, e - depth as i64) * 2 - e
}

fn main() {
    println!("{}", a1(-1, 0x1_0000_0001));
    println!("{}", a2(1, 2, 3, 0x1_0000_0000));
    println!("{}", a3(0x1_0000_0000, -1, 0x2_0000_0000));
    println!("{}", a4(7, 0x1_0000_0000, -3, 5_000_000_000, 99));
    println!("{}", a5(200, -1 << 40, 60000, 1 << 50, 9, -7, true));
    println!("{}", a5(1, 2, 3, 4, 5, 6, false));
    println!("{}", a6(1.5, -4, 0.25, 1 << 40, 0.125));
    println!("{}", a7(1, (2, 3), 4));
    println!("{}", a7(-1, (-2, 1 << 33), 9));
    println!("{:x}", a8(1, 0x10, 0x100, 0x1_0000_0000, 0xffff_ffff, u64::MAX >> 6));
    println!("{}", chain(10, 1, 2, 3, 4, 5));
    println!("{}", chain(20, -1, 1 << 35, 7, 3, -1 << 20));
}
