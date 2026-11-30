//@ milestone: M6
// std::char: from_digit, from_u32, from_u32_unchecked, MAX and
// REPLACEMENT_CHARACTER.
use std::char;
fn main() {
    println!("{:?} {:?} {:?}", char::from_digit(7, 10), char::from_digit(11, 16), char::from_digit(10, 10));
    for &i in [0x41u32, 0xD7FF, 0xD800, 0xDFFF, 0xE000, 0x10FFFF, 0x110000, 0x1F980].iter() {
        println!("{:x} {:?}", i, char::from_u32(i));
    }
    let c = unsafe { char::from_u32_unchecked(0x263A) };
    println!("{} {}", c, c.len_utf8());
    let (max, rep) = (char::MAX, char::REPLACEMENT_CHARACTER);
    println!("{:?} {} {:?} {}", max, max as u32, rep, rep.len_utf8());
}
