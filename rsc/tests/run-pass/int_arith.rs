//@ milestone: M1
fn main() {
    let a = 17;
    let b = 5;
    println!("{} {} {} {} {}", a + b, a - b, a * b, a / b, a % b);
    println!("{} {}", -a / b, -a % b);
    println!("{} {}", a / -b, a % -b);
    println!("{}", 2 + 3 * 4 - 10 / 2);
    println!("{}", (2 + 3) * (4 - 10) / 2);
    let mut x = 1;
    x += 4;
    x *= 3;
    x -= 2;
    x /= 2;
    x %= 4;
    println!("x = {}", x);
    let neg = -(-7);
    println!("{} {}", neg, -neg);
    println!("{}", 1_000_000 * 2_000);
}
