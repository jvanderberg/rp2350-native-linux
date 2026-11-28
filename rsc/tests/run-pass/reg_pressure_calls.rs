//@ milestone: M2
fn noise(x: i32) -> i32 {
    (x * 1103 + 12345) % 32749
}

fn noise64(x: u64) -> u64 {
    (x * 1_103_515_245 + 1442695040888963407 % 1_000_000_007) % 4_294_967_311
}

fn run(n: i32) -> i32 {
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
    for t in 0..n {
        a = noise(a + t);
        b = noise(b + a);
        c = noise(c) ^ b;
        d = noise(d + c) % 1000;
        e = noise(e - d);
        f = noise(f) + e % 7;
        g = noise(g + f);
        h = noise(h ^ g);
        i = noise(i + h) - a;
        j = noise(j + i + t);
    }
    a + b + c + d + e + f + g + h + i + j
}

fn run64(n: u32) -> u64 {
    let mut a: u64 = 11;
    let mut b: u64 = 22;
    let mut c: u64 = 33;
    let mut d: u64 = 44;
    let mut e: u64 = 55;
    let mut f: u64 = 66;
    for _ in 0..n {
        a = noise64(a + f);
        b = noise64(b ^ a);
        c = noise64(c + b);
        d = noise64(d + (c >> 3));
        e = noise64(e ^ d);
        f = noise64(f + e);
    }
    a ^ b ^ c ^ d ^ e ^ f
}

fn main() {
    println!("{}", run(1));
    println!("{}", run(500));
    println!("{}", run64(1));
    println!("{}", run64(300));
}
