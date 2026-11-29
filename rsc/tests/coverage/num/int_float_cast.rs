//@ rank: 1
//@ item: x as f64 / n as f64 averages
//@ src: std
fn main() {
    let v = vec![3, 4, 8];
    let sum: i32 = v.iter().sum();
    let avg = sum as f64 / v.len() as f64;
    println!("{avg} {:.2}", avg);
    let pct = 7 as f32 / 9 as f32 * 100.0;
    println!("{pct:.1}%");
    let n = (avg * 10.0) as i64;
    println!("{n}");
}
