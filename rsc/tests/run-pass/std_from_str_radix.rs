//@ milestone: M6
// G54: from_str_radix on the integer types.
fn main() {
    println!("{:?} {:?} {:?}", i32::from_str_radix("-ff", 16), u8::from_str_radix("11111111", 2), u8::from_str_radix("100000000", 2));
    println!("{:?} {:?} {:?}", i64::from_str_radix("zZ", 36), u16::from_str_radix("+777", 8), u32::from_str_radix("-1", 10));
    println!("{:?} {:?} {:?}", i8::from_str_radix("-80", 16), i8::from_str_radix("-81", 16), usize::from_str_radix("", 10));
    println!("{:?} {:?} {:?}", u64::from_str_radix("ffffffffffffffff", 16), i16::from_str_radix("1g", 16), isize::from_str_radix("-", 7));
    let hex = "1a2B";
    let n = u32::from_str_radix(hex, 16).unwrap();
    println!("{} {}", n, i32::from_str_radix("-101", 2).unwrap());
}
