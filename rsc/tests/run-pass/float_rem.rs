//@ milestone: M2
fn rem(a: f64, b: f64) -> f64 {
    a % b
}

fn main() {
    let xs = [5.5, -5.5, 0.0, 1e300, 7.0, -0.0];
    let ys = [2.0, -2.0, 0.3, 1e-300, 7.0, 1.0];
    for i in 0..xs.len() {
        for j in 0..ys.len() {
            print!("{} ", rem(xs[i], ys[j]));
        }
        println!();
    }
    let inf = 1.0 / rem(1.0, 1.0);
    println!("{} {} {}", rem(inf, 2.0), rem(2.0, inf), rem(1.0, 0.0));
    let a: f32 = 10.75;
    let b: f32 = -3.5;
    println!("{} {}", a % b, b % a);
}
