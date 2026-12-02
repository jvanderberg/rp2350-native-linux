//@ milestone: M2
fn shl(x: u64, n: u32) -> u64 {
    x << n
}

fn shr(x: u64, n: u32) -> u64 {
    x >> n
}

fn sar(x: i64, n: u32) -> i64 {
    x >> n
}

fn rotl(x: u64, n: u32) -> u64 {
    if n == 0 { x } else { (x << n) | (x >> (64 - n)) }
}

fn main() {
    let x: u64 = 0x8000_0000_0000_0001;
    let mut n: u32 = 0;
    while n < 64 {
        println!("{} {:x} {:x} {:x}", n, shl(x, n), shr(x, n), rotl(0x0123_4567_89ab_cdef, n));
        n += 7;
    }
    let edges = [0u32, 1, 31, 32, 33, 63];
    for i in 0..edges.len() {
        let k = edges[i];
        println!("{} {} {} {}", k, shl(1, k), shr(u64::MAX, k), sar(i64::MIN, k));
        println!("  {} {}", sar(-1, k), sar(0x4000_0000_0000_0000, k));
    }
    let y: i64 = -0x1234_5678_9abc;
    println!("{} {} {}", y >> 4, y >> 36, y << 12);
    let s: u8 = 40;
    println!("{}", 3u64 << s);
    let t: i16 = 3;
    println!("{}", 0xffu64 << t);
    let w: u32 = 0xdead_beef;
    println!("{:x} {:x}", (w as u64) << 32, ((w as u64) << 32) >> 16);
}
