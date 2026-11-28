//@ milestone: M2
fn mul(a: i64, b: i64) -> i64 {
    a * b
}

fn main() {
    println!("{}", mul(3_037_000_499, 3_037_000_499));
    println!("{}", mul(-4_611_686_018_427_387_904, 2));
    println!("{}", mul(i64::MIN, -1));
}
