//@ rank: 2
//@ item: sum::<f64>(), average
//@ src: std
fn main() {
    let v = vec![1.5, 2.25, 3.0];
    let s: f64 = v.iter().sum();
    let avg = s / v.len() as f64;
    let p: f32 = [1.5f32, 2.0].iter().product();
    println!("{s} {avg:.3} {p}");
}
