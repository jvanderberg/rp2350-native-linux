//@ rank: 2
//@ item: division by zero panic
//@ src: std
fn div(a: i32, b: i32) -> i32 {
    a / b
}
fn main() {
    println!("{}", div(7, 2));
    println!("{}", div(i32::MIN, -1 + 2));
    println!("{}", div(1, 0));
}
