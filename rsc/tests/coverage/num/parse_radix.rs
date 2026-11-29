//@ rank: 2
//@ item: i64::from_str_radix, u8::from_str_radix(.., 16)
//@ src: std
fn main() {
    println!("{:?}", i64::from_str_radix("-ff", 16));
    println!("{:?} {:?}", u8::from_str_radix("1010", 2), u32::from_str_radix("zz", 36));
    println!("{}", u8::from_str_radix("1g", 16).is_err());
    let hex = "1a2b";
    let bytes: Vec<u8> = (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect();
    println!("{:?}", bytes);
}
