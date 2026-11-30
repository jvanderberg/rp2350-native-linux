//@ rank: 4
//@ item: {:e}, {:E}
//@ src: std
fn main() {
    println!("{:e} {:E}", 1234.5, 0.00012);
    println!("{:e} {:.2e}", 1e100, 123456.0);
    println!("{:e}", 5);
}
