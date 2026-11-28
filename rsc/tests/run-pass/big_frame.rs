//@ milestone: M2
fn fill(n: u64) -> [u64; 600] {
    let mut a = [0u64; 600];
    for i in 0..600 {
        a[i] = (i as u64 * n) ^ (i as u64) << 20;
    }
    a
}

fn total(a: [u64; 600], k: usize) -> u64 {
    let mut s = 0;
    let mut i = k;
    while i < a.len() {
        s += a[i] % 1_000_003;
        i += 7;
    }
    s
}

fn locals_after(seed: i32) -> i64 {
    let mut big = [0i32; 1200];
    let mut x: i64 = seed as i64;
    let mut y: i16 = -3;
    let mut z: u8 = 7;
    let mut f: f64 = 0.5;
    for i in 0..big.len() {
        big[i] = (i as i32 * seed) % 1009;
        x += big[i] as i64;
        y = (y + 1) % 100;
        z = (z % 100) + 1;
        f = f * 0.999 + big[i] as f64 * 0.001;
    }
    let tail = (big[1199], big[0], big[600]);
    x + y as i64 + z as i64 + f as i64 + tail.0 as i64 + tail.1 as i64 + tail.2 as i64
}

struct Huge {
    head: u32,
    body: [u8; 5000],
    tail: u32,
}

fn huge(n: u32) -> Huge {
    let mut h = Huge { head: n, body: [0; 5000], tail: !n };
    for i in 0..5000 {
        h.body[i] = (i as u32 * n % 251) as u8;
    }
    h
}

fn huge_sum(h: &Huge) -> u32 {
    let mut s = h.head ^ h.tail;
    for i in 0..h.body.len() {
        s += h.body[i] as u32;
    }
    s
}

fn main() {
    let a = fill(3);
    println!("{} {} {}", a[0], a[1], a[599]);
    println!("{}", total(a, 0));
    println!("{}", total(fill(1 << 33), 3));
    println!("{}", locals_after(17));
    let h = huge(13);
    let g = h;
    println!("{} {} {}", huge_sum(&g), g.body[4999], g.tail);
}
