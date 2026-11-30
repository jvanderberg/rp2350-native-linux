//@ milestone: M6
//@ std-lite: oracle-only
//@ std-lite: 32-bit-only
// G84: float math, f64 and f32: libm's (sqrt, powf, the trig and
// hyperbolic functions, exp and the logs, hypot, mul_add), core's
// formulas (clamp, div_euclid, rem_euclid, to_degrees, ..) and bit-level
// methods (copysign, total_cmp, is_finite, ..). A's r1 sqrt; P44's clamp.
fn dist(a: (f64, f64), b: (f64, f64)) -> f64 {
    ((a.0 - b.0) * (a.0 - b.0) + (a.1 - b.1) * (a.1 - b.1)).sqrt()
}

fn main() {
    // (no f64::NAN or f64::INFINITY until G14: computed)
    let nan = 0.0f64 / 0.0;
    let inf = 1.0f64 / 0.0;
    println!("{} {} {}", 2.0f64.sqrt(), dist((0.0, 0.0), (3.0, 4.0)), (-1.0f64).sqrt().is_nan());
    println!("{} {} {}", 2.0f32.sqrt(), 27.0f64.cbrt(), 2.0f64.powf(10.5));
    println!("{} {} {}", 1.0f64.exp(), 10.0f64.ln(), 1000.0f64.log10());
    println!("{} {} {}", 8.0f64.log2(), 81.0f64.log(3.0), 1e-10f64.ln_1p());
    println!("{} {} {}", 0.5f64.sin(), 0.5f64.cos(), 0.5f64.tan());
    println!("{} {} {}", 0.5f64.asin(), 0.5f64.acos(), 1.0f64.atan());
    println!("{} {}", 1.0f64.atan2(-1.0), (-0.0f64).atan2(-1.0));
    println!("{} {} {}", 1.0f64.sinh(), 1.0f64.cosh(), 0.5f64.tanh());
    println!("{} {} {}", 1.0f64.asinh(), 2.0f64.acosh(), 0.5f64.atanh());
    println!("{} {} {}", 3.0f64.hypot(4.0), 0.1f64.mul_add(10.0, -1.0), 2.0f64.exp2());
    let (s, c) = 1.0f64.sin_cos();
    println!("{} {} {}", s, c, 1e-5f64.exp_m1());
    // f32: its own libm calls
    println!("{} {} {}", 0.5f32.sin(), 2.0f32.powf(0.5), 10.0f32.ln());
    println!("{} {} {}", 1.0f32.atan2(2.0), 3.0f32.hypot(4.0), 0.25f32.acos());
    // P44: clamp; the formulas
    println!("{} {} {}", 1.5f64.clamp(0.0, 1.0), (-0.5f64).clamp(0.0, 1.0), 0.25f32.clamp(0.0, 1.0));
    println!("{} {}", nan.clamp(0.0, 1.0).is_nan(), 7.0f64.clamp(7.0, 7.0));
    println!("{} {} {} {}", (-7.5f64).div_euclid(2.0), (-7.5f64).rem_euclid(2.0), 7.5f64.div_euclid(-2.0), 7.5f32.rem_euclid(-2.0));
    println!("{} {} {}", 180.0f64.to_radians(), 1.0f64.to_degrees(), 90.0f32.to_radians());
    println!("{} {} {}", 4.0f64.recip(), (-3.75f64).fract(), 2.5f32.fract());
    // the bit-level ones
    println!("{} {} {}", 3.0f64.copysign(-0.0), (-2.0f32).copysign(1.0), nan.copysign(-1.0).is_sign_negative());
    println!("{} {} {}", inf.is_finite(), (-inf).is_infinite(), nan.is_finite());
    println!("{} {} {}", (-0.0f64).is_sign_negative(), 0.0f64.is_sign_positive(), (-1.0f32).is_sign_negative());
    let mut v = vec![2.5f64, -0.0, nan, 0.0, -1.0, inf, -nan, 1e-300];
    v.sort_by(|a, b| a.total_cmp(b));
    println!("{:?}", v);
    println!("{:?} {:?}", 1.0f32.total_cmp(&-1.0), (-0.0f64).total_cmp(&0.0));
}
