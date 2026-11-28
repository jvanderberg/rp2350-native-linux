//@ milestone: M2
fn ops(a: f32, b: f32) {
    println!("{} {} {} {} {}", a + b, a - b, a * b, a / b, a % b);
    println!("  {} {} {} {}", a < b, a == b, -a, (a as f64) * (b as f64));
}

fn newton(x: f32) -> f32 {
    let mut g = x / 2.0;
    for _ in 0..20 {
        g = (g + x / g) / 2.0;
    }
    g
}

fn main() {
    ops(1.5, 0.25);
    ops(-7.0, 3.0);
    ops(1e20, 1e-20);
    ops(3.4e38, 10.0);
    ops(1.0e-38, 1.0e10);
    ops(0.1, 0.3);
    println!("{} {} {}", newton(2.0), newton(1e10), newton(0.0001));
    let mut v: f32 = 1.0;
    let mut k = 0;
    while v + 1.0 != v {
        v *= 2.0;
        k += 1;
    }
    println!("{} {}", k, v);
    let d: f64 = 0.1;
    let e = d as f32;
    println!("{} {} {}", e, e as f64, (e as f64) == d);
    println!("{} {}", 1e39f64 as f32, -1e-50f64 as f32);
    println!("{}", f32::MIN_POSITIVE);
}
