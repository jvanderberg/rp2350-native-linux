//@ milestone: M2
fn split(x: u64) -> (u32, u32) {
    ((x >> 32) as u32, x as u32)
}

fn stats(xs: &[i32]) -> (i32, i32, i64, f64, bool) {
    let mut mn = xs[0];
    let mut mx = xs[0];
    let mut s: i64 = 0;
    for i in 0..xs.len() {
        if xs[i] < mn { mn = xs[i]; }
        if xs[i] > mx { mx = xs[i]; }
        s += xs[i] as i64;
    }
    (mn, mx, s, s as f64 / xs.len() as f64, s % 2 == 0)
}

fn swap3(t: (u8, i64, char)) -> (char, i64, u8) {
    (t.2, -t.1, t.0)
}

fn nested(n: i32) -> ((i32, i32), (u64, (bool, i8))) {
    ((n, n * n), (n as u64 * 3, (n < 0, n as i8)))
}

fn divmod(a: i32, b: i32) -> (i32, i32) {
    (a / b, a % b)
}

fn main() {
    let (h, l) = split(0x1234_5678_9abc_def0);
    println!("{:x} {:x}", h, l);
    let (mn, mx, s, avg, even) = stats(&[5, -3, 99, 12, 7, -40, 0]);
    println!("{} {} {} {} {}", mn, mx, s, avg, even);
    let t = swap3((200, 1 << 40, 'z'));
    println!("{} {} {}", t.0, t.1, t.2);
    let ((a, b), (c, (d, e))) = nested(-300);
    println!("{} {} {} {} {}", a, b, c, d, e);
    let mut q = 0;
    let mut r = 1000;
    for _ in 0..4 {
        let t = divmod(r, 7);
        q += t.0;
        r = t.1 * 100 + t.0;
    }
    println!("{} {}", q, r);
    let pairs = [(1u8, 2u64), (3, 4), (5, 6)];
    let mut acc = (0u32, 0u64);
    for i in 0..pairs.len() {
        acc = (acc.0 + pairs[i].0 as u32, acc.1 * 10 + pairs[i].1);
    }
    println!("{:?}", acc);
}
