//@ rank: 1
//@ item: + - * / % on ints; negative division and remainder
//@ src: Book 3.2
fn main() {
    let a = 17;
    let b = 5;
    println!("{} {} {} {} {}", a + b, a - b, a * b, a / b, a % b);
    println!("{} {}", -17 / 5, -17 % 5);
    println!("{} {}", 17 / -5, 17 % -5);
    let x: u64 = 1 << 40;
    println!("{}", x / 3);
    let y: i64 = -(1 << 40);
    println!("{}", y % 7);
}
