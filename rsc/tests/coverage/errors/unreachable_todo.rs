//@ rank: 2
//@ item: unreachable!, todo!, unimplemented!
//@ src: std
fn kind(n: u32) -> &'static str {
    match n % 3 {
        0 => "zero",
        1 => "one",
        2 => "two",
        _ => unreachable!("n % 3 was {}", n % 3),
    }
}
#[allow(dead_code)]
fn later() -> i32 {
    todo!()
}
#[allow(dead_code)]
fn never() {
    unimplemented!("not yet")
}
fn main() {
    println!("{} {}", kind(4), kind(9));
    let x: Option<i32> = None;
    let _ = x.unwrap_or_else(|| todo!("handle none"));
}
