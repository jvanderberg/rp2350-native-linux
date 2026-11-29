//@ rank: 1
//@ item: += and friends, bit ops, shifts
//@ src: std
fn main() {
    let mut x = 10;
    x += 5; x -= 3; x *= 2; x /= 4; x %= 4;
    println!("{x}");
    let mut b: u32 = 0b1100;
    b |= 0b0001; b &= 0b1101; b ^= 0b0100; b <<= 2; b >>= 1;
    println!("{b}");
    println!("{} {} {} {}", 6 & 3, 6 | 3, 6 ^ 3, !6u8);
    println!("{} {}", -16i32 >> 2, 1u64 << 63);
}
