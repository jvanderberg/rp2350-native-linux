//@ rank: 2
//@ item: (b'a' + 1) as char, c as u8 - b'0', char::from_digit, char::from_u32
//@ src: std
fn main() {
    let c = (b'a' + 2) as char;
    let d = ('a' as u8 + 25) as char;
    let digit = '7' as u8 - b'0';
    let n = '9' as u32 - '0' as u32;
    println!("{c} {d} {digit} {n}");
    println!("{:?} {:?}", char::from_digit(7, 10), char::from_digit(11, 16));
    println!("{:?} {:?}", char::from_u32(0x41), char::from_u32(0xD800));
    println!("{}", char::from(65u8));
    let shifted: String = "abz".chars().map(|c| (((c as u8 - b'a' + 1) % 26) + b'a') as char).collect();
    println!("{shifted}");
}
