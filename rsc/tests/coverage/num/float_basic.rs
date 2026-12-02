//@ rank: 1
//@ item: abs, powi, floor, ceil, round, trunc
//@ src: std
fn main() {
    let x = -3.7f64;
    println!("{} {} {} {} {} {}", x.abs(), x.floor(), x.ceil(), x.round(), x.trunc(), 2.5f64.round());
    println!("{} {}", 2.0f64.powi(10), 1.5f32.powi(-2));
    println!("{}", (0.1f64 + 0.2).round());
}
