//@ milestone: M2
fn mul(a: i16, b: i16) -> i16 {
    a * b
}

fn main() {
    println!("{}", mul(181, 181));
    println!("{}", mul(-128, 256));
    println!("{}", mul(182, 181));
}
