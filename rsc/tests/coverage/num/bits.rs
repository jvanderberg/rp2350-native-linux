//@ rank: 3
//@ item: count_ones, leading_zeros, trailing_zeros, rotate_left, swap_bytes
//@ src: std
fn main() {
    let x: u32 = 0b1011_0000;
    println!("{} {} {}", x.count_ones(), x.leading_zeros(), x.trailing_zeros());
    println!("{} {}", x.count_zeros(), 0u8.leading_zeros());
    println!("{:#x} {:#x}", 0x12345678u32.rotate_left(8), 0x12345678u32.swap_bytes());
    println!("{}", (-1i16).count_ones());
}
