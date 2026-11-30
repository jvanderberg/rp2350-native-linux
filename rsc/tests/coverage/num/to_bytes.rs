//@ rank: 4
//@ item: to_le_bytes, from_be_bytes
//@ src: std
fn main() {
    let x: u32 = 0x12345678;
    println!("{:?} {:?}", x.to_le_bytes(), x.to_be_bytes());
    println!("{:#x}", u32::from_be_bytes([0xde, 0xad, 0xbe, 0xef]));
    println!("{}", i16::from_le_bytes([0xff, 0xff]));
}
