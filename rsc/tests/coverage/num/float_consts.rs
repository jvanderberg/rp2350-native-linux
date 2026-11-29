//@ rank: 2
//@ item: f64::consts::PI, E, f64::EPSILON, INFINITY, NAN, f64::MAX
//@ src: std
use std::f64::consts::{E, PI};
fn main() {
    println!("{} {}", PI, E);
    println!("{} {}", std::f64::consts::TAU, std::f32::consts::PI);
    println!("{} {} {}", f64::EPSILON, f64::INFINITY, f64::NEG_INFINITY);
    println!("{} {} {}", f64::NAN.is_nan(), f64::MAX, f32::MIN);
    let area = PI * 2.0 * 2.0;
    println!("{area:.3}");
}
