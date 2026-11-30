//@ rank: 3
//@ item: hypot, to_degrees, to_radians, fract, signum, mul_add, cbrt
//@ src: std
fn main() {
    println!("{:.6} {:.6}", 3.0f64.hypot(4.0), std::f64::consts::PI.to_degrees());
    println!("{:.6} {:.6}", 180.0f64.to_radians(), 3.75f64.fract());
    println!("{} {}", (-2.5f64).signum(), 2.0f64.mul_add(3.0, 1.0));
    println!("{:.6} {}", 27.0f64.cbrt(), 9.0f64.recip());
}
