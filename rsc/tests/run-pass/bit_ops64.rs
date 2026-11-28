//@ milestone: M2
fn popcount(mut x: u64) -> u32 {
    let mut n = 0;
    while x != 0 {
        x &= x - 1;
        n += 1;
    }
    n
}

fn reverse(x: u64) -> u64 {
    let mut r: u64 = 0;
    for i in 0..64 {
        if x & (1 << i) != 0 {
            r |= 1 << (63 - i);
        }
    }
    r
}

fn leading_zeros(x: u64) -> u32 {
    let mut n = 0;
    let mut bit: u64 = 1 << 63;
    while bit != 0 && x & bit == 0 {
        n += 1;
        bit >>= 1;
    }
    n
}

fn main() {
    let a: u64 = 0xf0f0_0000_ffff_1234;
    let b: u64 = 0x0ff0_ffff_0000_4321;
    println!("{:x} {:x} {:x} {:x}", a & b, a | b, a ^ b, !a);
    let c: i64 = -0x0123_4567_89ab_cdef;
    println!("{} {} {} {}", c & 0xff, c | 1, c ^ -1, !c);
    let xs = [0u64, 1, u64::MAX, 0x8000_0000, 0x1_0000_0000, 0xdead_beef_cafe_f00d];
    for i in 0..xs.len() {
        println!("{:x}: {} {:x} {}", xs[i], popcount(xs[i]), reverse(xs[i]), leading_zeros(xs[i]));
    }
    let mut x: u64 = 88172645463325252;
    for _ in 0..8 {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        println!("{}", x);
    }
    println!("{:b}", 0x5555_0000_aaaa_ffffu64);
    println!("{:o}", u64::MAX);
}
