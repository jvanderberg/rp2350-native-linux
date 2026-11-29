//@ rank: 3
//@ item: f64 and f32 printing edge cases (0.1+0.2, 1e21, -0.0, inf, NaN)
//@ src: std
fn main() {
    println!("{} {} {}", 0.1 + 0.2, 1e21, 1e-7);
    println!("{} {} {}", -0.0, f64::INFINITY, -f64::INFINITY);
    println!("{} {}", f64::NAN, 1.0f64 / 3.0);
    println!("{} {} {}", 100.0, 1.5e300, f64::MIN_POSITIVE);
    println!("{} {}", 0.3f32, 16777217.0f32);
    println!("{:?} {:?} {:?}", 1.0, 1e21, 0.1f32);
    println!("{}", 123456789012345680.0);
}
