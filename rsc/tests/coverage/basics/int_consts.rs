//@ rank: 2
//@ item: i32::MAX, u8::MIN, u64::MAX, usize::MAX
//@ src: std
fn main() {
    println!("{} {}", i32::MAX, i32::MIN);
    println!("{} {}", u8::MIN, u8::MAX);
    println!("{} {}", u64::MAX, i64::MIN);
    println!("{}", usize::MAX);
    println!("{}", i16::BITS);
}
