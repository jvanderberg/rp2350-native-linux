//@ rank: 1
//@ item: f64 and f32 arithmetic and printing
//@ src: Book 3.2
fn main() {
    let x = 2.0;
    let y: f32 = 3.0;
    println!("{}", x * 1.5);
    println!("{}", y / 2.0);
    println!("{}", 10.0_f64 / 3.0);
    println!("{}", 0.1 + 0.2);
    println!("{}", -7.5 % 2.0);
    let z = 1e10;
    println!("{} {}", z, 1.0 / 3.0_f32);
    println!("{}", 5.0 - 5.0);
}
