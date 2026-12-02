//@ milestone: M2
fn main() {
    let a = 1.5;
    let b = 0.25;
    println!("{} {} {} {}", a + b, a - b, a * b, a / b);
    println!("{}", 0.1 + 0.2);
    println!("{} {}", 1.0, 1.0f64 / 3.0);
    println!("{:?} {:?}", 1.0, 2.5);
    println!("{}", 1e21);
    println!("{} {}", 1e-7, 123456789.125);
    println!("{}", -0.0);
    let zero = 0.0;
    println!("{} {} {}", 1.0 / zero, -1.0 / zero, zero / zero);
    println!("{}", f64::MAX);
    println!("{}", f64::MIN_POSITIVE);
    println!("{} {}", 7.0 % 2.5, -7.5 % 2.0);
    let mut x = 1.0;
    for _ in 0..10 {
        x = x * 1.1;
    }
    println!("{}", x);
    println!("{} {} {}", 2.0 < 3.0, zero / zero == zero / zero, -0.0 == 0.0);
    let t = 100.0f64;
    println!("{}", t);
}
