//@ rank: 2
//@ item: &'static str return and constants
//@ src: Book 10.3
const NAME: &'static str = "rsc";
fn pick(n: i32) -> &'static str {
    match n {
        0 => "zero",
        1 => "one",
        _ => "many",
    }
}
fn main() {
    let s: &'static str = "I have a static lifetime.";
    println!("{s} {NAME} {} {}", pick(1), pick(7));
}
