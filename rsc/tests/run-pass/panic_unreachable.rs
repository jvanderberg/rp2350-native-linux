//@ milestone: M2
fn kind(n: u8) -> &'static str {
    match n % 3 {
        0 => "zero",
        1 => "one",
        2 => "two",
        _ => unreachable!(),
    }
}

fn main() {
    println!("{} {} {}", kind(3), kind(4), kind(5));
    let x = kind(7);
    if x == "one" {
        unreachable!("x is {}", x);
    }
}
