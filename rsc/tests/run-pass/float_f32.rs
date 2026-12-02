//@ milestone: M2
fn main() {
    let a: f32 = 0.1;
    let b: f32 = 0.2;
    println!("{}", a + b);
    println!("{} {}", 1.0f32 / 3.0, 2.0f32 / 3.0);
    println!("{:?}", 3.0f32);
    println!("{}", 16777216.0f32 + 1.0);
    println!("{}", f32::MAX);
    println!("{}", f32::EPSILON);
    let c = (a as f64) * 3.0;
    println!("{}", c);
    let mut s: f32 = 0.0;
    for i in 1..=100 {
        s += 1.0 / i as f32;
    }
    println!("{}", s);
    let big: f32 = 1.0e30;
    println!("{}", big * big);
    println!("{}", -1.5e-10f32);
}
