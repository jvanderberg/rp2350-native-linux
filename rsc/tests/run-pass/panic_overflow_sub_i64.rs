//@ milestone: M2
fn sub(a: i64, b: i64) -> i64 {
    a - b
}

fn main() {
    println!("{}", sub(i64::MIN, -1));
    println!("{}", sub(0, i64::MAX));
    println!("{}", sub(-2, i64::MAX));
}
