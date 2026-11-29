//@ rank: 3
//@ item: i32::abs(x), u32::max(a, b), i32::pow(2, 3) by path
//@ src: std
fn main() {
    println!("{} {} {}", i32::abs(-4), u32::max(3, 8), i32::pow(2, 5));
    println!("{} {}", i64::min(-1, 1), f64::max(1.5, 0.5));
    let v: Vec<i32> = vec![-1, 2].into_iter().map(i32::abs).collect();
    println!("{:?} {}", v, u8::is_ascii_digit(&b'7'));
}
