//@ milestone: M2
fn popcount(mut x: u32) -> u32 {
    let mut c = 0;
    while x != 0 {
        c += x & 1;
        x >>= 1;
    }
    c
}

fn main() {
    let a: u32 = 0b1100_1010;
    let b: u32 = 0b1010_0110;
    println!("{} {} {} {}", a & b, a | b, a ^ b, !a);
    println!("{} {}", a << 4, a >> 3);
    let n: i32 = -16;
    println!("{} {}", n >> 2, n << 2);
    println!("{}", !0i32);
    println!("{} {}", popcount(a), popcount(u32::MAX));
    let mut flags: u8 = 0;
    flags |= 1 << 3;
    flags |= 1 << 0;
    flags &= !(1 << 0);
    flags ^= 0xF0;
    println!("{}", flags);
    let big: u64 = 0xDEAD_BEEF_0000_0000;
    println!("{} {}", big >> 32, (big >> 48) & 0xFF);
    let s: i64 = -1;
    println!("{}", (s as u64) >> 60);
}
