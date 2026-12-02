//@ milestone: M2
fn div(a: i64, b: i64) -> i64 {
    a / b
}

fn main() {
    println!("{}", div(i64::MIN, 1));
    println!("{}", div(i64::MIN, 2));
    println!("{}", div(i64::MIN, -1));
}
