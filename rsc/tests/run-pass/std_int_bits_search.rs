//@ milestone: M6
//@ std-lite: oracle-only
//@ std-lite: 32-bit-only
// G68: rotate_left/right, swap_bytes, reverse_bits, wrapping_/checked_
// shl and shr, wrapping_neg, checked_neg, count_zeros, leading/trailing
// ones, unsigned_abs, ilog2, ilog10, isqrt (P31); G96: to/from_le, be and
// ne bytes (P46; usize's 4 on the board); G97: binary_search_by,
// binary_search_by_key, partition_point (P47).
fn crc_step(h: u32, b: u8) -> u32 {
    (h ^ b as u32).rotate_left(5).wrapping_mul(0x9E37_79B1)
}

fn main() {
    println!("{:x} {:x} {:x}", 0x12u32.rotate_left(8), 0x1234u16.rotate_right(4), 0x8000_0001u32.rotate_left(1));
    println!("{:x} {:x} {}", 0x1234_5678u32.swap_bytes(), 0b0000_0110u8.reverse_bits(), (-2i8).reverse_bits());
    println!("{} {} {:?} {:?}", 1u32.wrapping_shl(33), (-16i32).wrapping_shr(2), 1u8.checked_shl(8), 128u8.checked_shr(7));
    println!("{} {} {:?} {:?}", 5u8.wrapping_neg(), (-128i8).wrapping_neg(), (-128i8).checked_neg(), 0u32.checked_neg());
    println!("{} {} {} {}", 0u16.count_zeros(), (-1i32).leading_ones(), 0b0111u8.trailing_ones(), (-128i8).unsigned_abs());
    println!("{} {} {} {:?}", 1000u32.ilog10(), 1025u32.ilog2(), 99u64.isqrt(), 0i32.checked_ilog2());
    let mut h = 0;
    for b in "hash".bytes() {
        h = crc_step(h, b);
    }
    println!("{:08x}", h);
    // bytes
    let n = 0x0102_0304u32;
    println!("{:?} {:?} {:?}", n.to_be_bytes(), n.to_le_bytes(), n.to_ne_bytes());
    println!("{} {} {}", u32::from_be_bytes([1, 2, 3, 4]), i16::from_le_bytes([0xFF, 0x7F]), i8::from_be_bytes([0x80]));
    println!("{:?} {}", 7usize.to_le_bytes(), u64::from_be_bytes([0, 0, 0, 0, 0, 0, 1, 0]));
    let mut buf = Vec::new();
    for v in [258u16, 3] {
        buf.extend_from_slice(&v.to_be_bytes());
    }
    println!("{:?} {}", buf, u16::from_be_bytes([buf[0], buf[1]]));
    // searches
    let v = [1, 3, 3, 5, 8, 13];
    println!("{:?} {:?} {:?}", v.binary_search_by(|x| x.cmp(&5)), v.binary_search_by(|x| x.cmp(&4)), v.binary_search_by(|x| x.cmp(&99)));
    let people = [("ann", 31), ("bob", 25), ("cy", 40)];
    println!("{:?} {:?}", people.binary_search_by_key(&"bob", |p| p.0), people.binary_search_by_key(&"dee", |p| p.0));
    println!("{} {}", v.partition_point(|&x| x < 5), v.partition_point(|&x| x < 100));
    let mut seen = Vec::new();
    let _ = v.binary_search_by(|x| {
        seen.push(*x);
        x.cmp(&3)
    });
    println!("{:?}", seen);
}
