//@ milestone: M6
//@ std-lite: oracle-only
// std::f64::consts and std::f32::consts (six of core's each, the same
// bits: `{:?}` is the shortest form that round-trips), by full path and
// by import; beside them the primitives' own
// items still resolve: f64::MAX, EPSILON, NAN, f32::MIN_POSITIVE,
// f64::from, <f64>::sqrt and a method call.
use std::f64::consts::PI;
use std::f32::consts as c32;

fn main() {
    let d = [
        std::f64::consts::PI, std::f64::consts::TAU, std::f64::consts::E,
        std::f64::consts::SQRT_2, std::f64::consts::LN_2, std::f64::consts::LN_10,
    ];
    for x in d.iter() {
        println!("{:?}", x);
    }
    let s = [c32::PI, c32::TAU, c32::E, c32::SQRT_2, c32::LN_2, c32::LN_10];
    for x in s.iter() {
        println!("{:?}", x);
    }
    let r = 2.0f64;
    println!("{:.6} {}", PI * r * r, PI == std::f64::consts::PI);
    // the primitives' own items
    println!("{:?} {:?} {:?} {}", f64::MAX, f64::EPSILON, f32::MIN_POSITIVE, f64::NAN.is_nan());
    let x = 2.0f64;
    println!("{} {} {}", f64::from(1u8), <f64>::sqrt(2.0), x.sqrt());
    println!("{} {}", f32::from(3u8) * c32::PI, (c32::PI as f64 - PI).abs() < 1e-6);
}
