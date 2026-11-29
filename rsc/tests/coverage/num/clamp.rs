//@ rank: 2
//@ item: clamp on ints
//@ src: std
fn main() {
    println!("{} {} {}", 15.clamp(0, 10), (-3).clamp(0, 10), 5u8.clamp(1, 9));
    let x: i64 = 1000;
    println!("{}", x.clamp(i64::MIN, 99));
}
