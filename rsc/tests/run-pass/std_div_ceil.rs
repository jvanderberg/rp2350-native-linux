//@ milestone: M6
//@ std-lite: oracle-only
// G143: unsigned div_ceil, next_multiple_of and checked_next_multiple_of
// (core's int_roundings, stable since 1.73), at edge values for each
// width; then div_ceil by zero, which panics at the caller (track_caller).
fn main() {
    let a = [0u8, 1, 2, 3, 7, 8, 127, 254, 255];
    let mut line = String::new();
    for &x in a.iter() {
        for &y in [1u8, 2, 3, 7, 255].iter() {
            let c = x.checked_next_multiple_of(y);
            let n = if c.is_some() { x.next_multiple_of(y) } else { 0 };
            line.push_str(&format!("{} {} {:?} ", x.div_ceil(y), n, c));
        }
        println!("{}", line);
        line.clear();
    }
    println!("{} {}", 7usize.div_ceil(2), 9u32.div_ceil(3));
    println!("{} {}", u16::MAX.div_ceil(2), 65535u16.next_multiple_of(1));
    println!("{} {:?} {:?}", u32::MAX.div_ceil(u32::MAX), u32::MAX.checked_next_multiple_of(2), 5u32.checked_next_multiple_of(0));
    println!("{} {}", u64::MAX.div_ceil(3), (u64::MAX - 5).next_multiple_of(5));
    println!("{} {}", 100usize.next_multiple_of(16), 0usize.next_multiple_of(16));
    let z = a.len() as u32 - 9;
    println!("{}", 3u32.div_ceil(z));
}
