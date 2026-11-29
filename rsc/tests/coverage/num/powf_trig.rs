//@ rank: 2
//@ item: powf, sin, cos, tan, atan2, exp, ln, log10, log2
//@ src: std
fn main() {
    let x = 2.0f64;
    println!("{:.6} {:.6}", x.powf(0.5), x.powf(3.0));
    println!("{:.6} {:.6} {:.6}", 1.0f64.sin(), 1.0f64.cos(), 1.0f64.tan());
    println!("{:.6} {:.6}", 1.0f64.atan2(2.0), 0.5f64.asin());
    println!("{:.6} {:.6} {:.6} {:.6}", 1.0f64.exp(), 10.0f64.ln(), 1000.0f64.log10(), 8.0f64.log2());
    println!("{:.4}", 2.0f32.powf(1.5));
}
