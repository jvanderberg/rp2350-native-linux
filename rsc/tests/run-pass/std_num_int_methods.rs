//@ milestone: M6
//@ std-lite: oracle-only
// The integer methods (3.6) on all ten types: pow, abs, signum,
// is_positive/is_negative, abs_diff, the checked_, wrapping_, saturating_
// and overflowing_ forms, checked_div/rem, rem_euclid/div_euclid, the bit
// counts, is_power_of_two; by method and by path.

fn main() {
    let x: i32 = -7;
    println!("{} {} {} {} {}", x.abs(), x.pow(3), x.signum(), x.is_negative(), x.is_positive());
    println!("{:?} {:?} {:?} {:?}", 200u8.checked_add(100), 5i64.checked_div(0), i32::MAX.checked_mul(2), i8::MIN.checked_div(-1));
    println!("{:?} {:?} {:?}", 7u16.checked_sub(9), 7i16.checked_rem(-2), i64::MIN.checked_rem(-1));
    println!("{} {} {}", 250u8.wrapping_add(10), 3u32.wrapping_sub(5), i64::MAX.wrapping_mul(3));
    println!("{} {} {} {}", i16::MIN.saturating_sub(1), 3u64.saturating_mul(u64::MAX), (-100i8).saturating_mul(2), 0usize.saturating_sub(1));
    println!("{:?} {:?} {:?}", i8::MAX.overflowing_add(1), u32::MAX.overflowing_mul(3), 0u8.overflowing_sub(1));
    println!("{} {} {} {}", (-7i32).rem_euclid(3), (-7i32).div_euclid(3), 7i32.div_euclid(-3), (-7i64).rem_euclid(-3));
    println!("{} {} {}", 7usize.rem_euclid(3), 3i32.abs_diff(-5), i8::MIN.abs_diff(i8::MAX));
    println!("{} {} {} {}", 0b1011u16.count_ones(), (-1i32).count_ones(), 1u32.leading_zeros(), 0u8.leading_zeros());
    println!("{} {} {} {}", 8i64.trailing_zeros(), 0i16.trailing_zeros(), 64u8.is_power_of_two(), 0u32.is_power_of_two());
    println!("{} {} {}", 2u64.pow(63), (-2i64).pow(63), 10isize.pow(0));
    println!("{} {} {}", 3.max(9), (-2i8).min(4), 15.clamp(0, 10));
    println!("{} {} {}", i32::abs(-3), u8::pow(2, 7), i64::checked_add(1, 2).unwrap());
    let mut total: u32 = 0;
    let mut n: u32 = 1;
    while let Some(next) = n.checked_mul(3) {
        total = total.wrapping_add(next);
        n = next;
    }
    println!("{} {}", n, total);
}
