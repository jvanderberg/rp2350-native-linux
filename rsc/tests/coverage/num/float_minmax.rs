//@ rank: 2
//@ item: f64::min, max, clamp, is_nan, is_finite
//@ src: std
fn main() {
    let a = 1.5f64;
    println!("{} {} {}", a.min(2.0), a.max(2.0), 7.5f64.clamp(0.0, 5.0));
    println!("{} {}", f64::NAN.max(1.0), (0.0f64 / 0.0).is_nan());
    println!("{} {}", (1.0f64 / 0.0).is_finite(), 3.0f64.is_finite());
    println!("{} {}", (-1.0f64).is_sign_negative(), 0.0f64.is_sign_positive());
}
