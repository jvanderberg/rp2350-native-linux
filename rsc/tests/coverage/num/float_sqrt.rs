//@ rank: 1
//@ item: sqrt
//@ src: std
fn main() {
    let x: f64 = 2.0;
    println!("{}", x.sqrt());
    let d = ((3.0f64 - 0.0).powi(2) + (4.0f64 - 0.0).powi(2)).sqrt();
    println!("{d}");
    println!("{}", 10f32.sqrt());
}
