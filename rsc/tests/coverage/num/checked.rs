//@ rank: 2
//@ item: checked_*, saturating_*, wrapping_*, overflowing_*
//@ src: std
fn main() {
    let a: u8 = 250;
    println!("{:?} {:?}", a.checked_add(5), a.checked_add(6));
    println!("{:?} {:?}", 5u32.checked_sub(6), 10i32.checked_div(0));
    println!("{} {}", a.saturating_add(10), 3u8.saturating_sub(5));
    println!("{} {}", a.wrapping_add(10), i32::MAX.wrapping_add(1));
    println!("{:?} {:?}", a.overflowing_add(10), 2i32.overflowing_mul(3));
    println!("{:?}", i64::MAX.checked_mul(2));
}
